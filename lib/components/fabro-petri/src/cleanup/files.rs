//! Single files of a workspace, on the host or in a sandbox.
//!
//! Every access takes a relative path and refuses to go through a symlink,
//! so nothing outside the workspace is ever read or removed.

use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

use fabro_types::BlobHash;
use tokio::fs;

use crate::checkpoint::{CheckpointError, RunWorkspaces, Site};

/// The largest file cleanup reads: a temporary output above this cannot be
/// proven unchanged and blocks.
pub const MAX_FILE_BYTES: usize = 10 * 1024 * 1024;

/// How long one file operation inside a sandbox may take.
const FILE_TIMEOUT: Duration = Duration::from_secs(60);

/// Names every component of `$1` below the workspace and says what is there,
/// stopping at the first symlink.
const PROBE_SCRIPT: &str = r#"set -f; IFS=/; cur=.
for part in $1; do cur="$cur/$part"; if [ -L "$cur" ]; then echo link; exit 0; fi; done
if [ ! -e "$cur" ]; then echo missing; elif [ -f "$cur" ]; then echo file; else echo other; fi"#;

/// What a relative path of a workspace holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Missing,
    File(Vec<u8>),
    /// A symlink at the path or in one of its parents, a directory or
    /// another non-file, or a file too large to check.
    Unsafe,
}

/// Why a workspace file could not be read or removed.
#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("the path is not a plain path inside the workspace")]
    Path,
    #[error("a workspace file could not be accessed")]
    Io(#[source] std::io::Error),
    #[error("a workspace file could not be accessed in the sandbox")]
    Sandbox(#[source] CheckpointError),
    #[error("the sandbox refused a workspace file operation")]
    Refused,
    #[error("the file changed after it was checked")]
    Changed,
}

/// Whether `path` is a relative path of plain components: no root, no `..`,
/// no `.`, no empty part and nothing inside `.git`.
#[must_use]
pub fn is_plain_relative(path: &str) -> bool {
    !path.is_empty()
        && !path.contains(['\0', '\n', '\\'])
        && path
            .split('/')
            .all(|part| !matches!(part, "" | "." | "..") && !part.eq_ignore_ascii_case(".git"))
}

/// What `path` holds in the workspace at `site`.
pub async fn probe(site: &Site, path: &str) -> Result<Found, FileError> {
    if !is_plain_relative(path) {
        return Err(FileError::Path);
    }
    match site {
        Site::Host(root) => probe_host(root, path).await,
        Site::Sandbox(env) => {
            let kind = shell(site, PROBE_SCRIPT, path).await?;
            match kind.trim() {
                "missing" => Ok(Found::Missing),
                "file" => match env
                    .read_file_limited(Path::new(path), MAX_FILE_BYTES)
                    .await
                {
                    Ok(Some(bytes)) => Ok(Found::File(bytes)),
                    Ok(None) => Ok(Found::Missing),
                    Err(_) => Err(FileError::Refused),
                },
                _ => Ok(Found::Unsafe),
            }
        }
    }
}

async fn probe_host(root: &Path, path: &str) -> Result<Found, FileError> {
    let mut current = root.to_path_buf();
    let mut metadata = None;
    for part in path.split('/') {
        current.push(part);
        match fs::symlink_metadata(&current).await {
            Ok(found) if found.file_type().is_symlink() => return Ok(Found::Unsafe),
            Ok(found) => metadata = Some(found),
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::NotFound | ErrorKind::NotADirectory
                ) =>
            {
                return Ok(Found::Missing);
            }
            Err(error) => return Err(FileError::Io(error)),
        }
    }
    match metadata {
        Some(metadata)
            if metadata.is_file()
                && usize::try_from(metadata.len()).is_ok_and(|len| len <= MAX_FILE_BYTES) =>
        {
            fs::read(&current)
                .await
                .map(Found::File)
                .map_err(FileError::Io)
        }
        _ => Ok(Found::Unsafe),
    }
}

/// Remove the file at `path`, only while it still holds the bytes `expected`
/// names.
pub async fn remove_unchanged(
    site: &Site,
    path: &str,
    expected: BlobHash,
) -> Result<(), FileError> {
    match probe(site, path).await? {
        Found::File(bytes) if BlobHash::new(&bytes) == expected => {}
        _ => return Err(FileError::Changed),
    }
    match site {
        Site::Host(root) => fs::remove_file(root.join(path))
            .await
            .map_err(FileError::Io),
        Site::Sandbox(_) => shell(site, r#"rm -f -- "./$1""#, path)
            .await
            .map(|_| ()),
    }
}

/// Run `script` in the sandbox's workspace with `argument` as `$1`.
async fn shell(site: &Site, script: &str, argument: &str) -> Result<String, FileError> {
    let Site::Sandbox(env) = site else {
        return Err(FileError::Path);
    };
    let output = RunWorkspaces::run_sandbox(
        env,
        "sh",
        &["-c", script, "sh", argument],
        "cleanup file access",
        &[],
        FILE_TIMEOUT,
    )
    .await
    .map_err(FileError::Sandbox)?;
    if output.success {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(FileError::Refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_relative_paths_are_accepted() {
        for path in ["tasks/plan.md", "a", "tasks/ship/test-engineer.md"] {
            assert!(is_plain_relative(path), "{path}");
        }
        for path in [
            "",
            "/etc/passwd",
            "../x",
            "tasks/../../x",
            "./x",
            "a//b",
            "a/",
            ".git/config",
            "a/.GIT/x",
            "a\nb",
        ] {
            assert!(!is_plain_relative(path), "{path:?}");
        }
    }

    #[tokio::test]
    async fn a_symlinked_parent_is_unsafe_and_nothing_behind_it_is_removed() {
        let outside = tempfile::tempdir().expect("a temp dir");
        std::fs::write(outside.path().join("plan.md"), "keep").expect("a file");
        let workspace = tempfile::tempdir().expect("a temp dir");
        std::os::unix::fs::symlink(outside.path(), workspace.path().join("tasks"))
            .expect("a symlink");
        let site = Site::Host(workspace.path().to_path_buf());

        assert_eq!(
            probe(&site, "tasks/plan.md").await.expect("probes"),
            Found::Unsafe
        );
        let removed = remove_unchanged(&site, "tasks/plan.md", BlobHash::new(b"keep")).await;
        assert!(matches!(removed, Err(FileError::Changed)), "{removed:?}");
        assert_eq!(
            std::fs::read_to_string(outside.path().join("plan.md")).expect("still there"),
            "keep"
        );
    }

    #[tokio::test]
    async fn a_file_that_changed_since_the_check_stays() {
        let workspace = tempfile::tempdir().expect("a temp dir");
        std::fs::write(workspace.path().join("plan.md"), "new").expect("a file");
        let site = Site::Host(workspace.path().to_path_buf());

        let removed = remove_unchanged(&site, "plan.md", BlobHash::new(b"old")).await;

        assert!(matches!(removed, Err(FileError::Changed)), "{removed:?}");
        assert!(workspace.path().join("plan.md").exists());
    }
}
