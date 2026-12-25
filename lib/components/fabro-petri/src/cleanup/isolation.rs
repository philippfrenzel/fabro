//! Hiding a versioned file from a workspace's working tree without a
//! deletion in the project's history.
//!
//! A tracked file gets Git's `skip-worktree` bit and leaves the working tree,
//! so `git status` stays clean and every checkpoint carries it unchanged.
//! The workspace also runs in sparse-checkout mode with the pattern `/*`: Git
//! then drops the bit as soon as a file is back at the path, so a new file
//! there is tracked like any other. `reset --hard` and `checkout -B` bring a
//! hidden file back, so the caller hides it again afterwards.

use fabro_types::BlobHash;
use tokio::fs;

use super::files::{self, FileError, Found};
use crate::checkpoint::{CheckpointError, RunWorkspaces, Site};

/// Marks a workspace whose sparse-checkout mode Fabro turned on.
pub(crate) const MARKER: &str = "fabro.cleanupSparse";

/// Why a file could not be hidden.
#[derive(Debug, thiserror::Error)]
pub enum IsolationError {
    #[error("the project uses sparse checkout itself, so a versioned file cannot be hidden")]
    SparseCheckoutInUse,
    #[error("the workspace's Git settings could not be prepared")]
    Git(#[from] CheckpointError),
    #[error("the workspace's sparse-checkout patterns could not be written")]
    Patterns(#[source] std::io::Error),
    #[error("Git 2.36 or newer is needed to hide a versioned file")]
    GitTooOld,
    #[error("a versioned file could not be hidden")]
    File(#[from] FileError),
}

/// Take `files` (path and fingerprint) out of the working tree at `site`.
/// Each file is removed only while it still holds the fingerprinted bytes.
/// A workspace with no repository has nothing versioned: its files are just
/// removed.
pub async fn hide(
    workspaces: &RunWorkspaces,
    site: &Site,
    files: &[(String, BlobHash)],
) -> Result<(), IsolationError> {
    if files.is_empty() {
        return Ok(());
    }
    let mut tracked = Vec::new();
    for (path, _) in files {
        if is_tracked(workspaces, site, path).await? {
            tracked.push(path.as_str());
        }
    }
    if !tracked.is_empty() {
        require_reappearing_files(workspaces, site).await?;
        enter_sparse_mode(workspaces, site).await?;
    }
    for (path, fingerprint) in files {
        if !tracked.contains(&path.as_str()) {
            files::remove_unchanged(site, path, *fingerprint).await?;
            continue;
        }
        // The bit is set only on the checked content, and taken back when
        // the file stays.
        match files::probe(site, path).await? {
            Found::File(content) if BlobHash::new(&content) == *fingerprint => {}
            _ => return Err(FileError::Changed.into()),
        }
        set_skip_worktree(workspaces, site, path, "--skip-worktree").await?;
        if let Err(error) = files::remove_unchanged(site, path, *fingerprint).await {
            set_skip_worktree(workspaces, site, path, "--no-skip-worktree").await?;
            return Err(error.into());
        }
    }
    Ok(())
}

/// Bring back whichever of `paths` an earlier check hid and never settled,
/// so a new check is about the whole set. Only a workspace Fabro put into
/// sparse-checkout mode has any, and only a missing file is written.
pub async fn reveal(
    workspaces: &RunWorkspaces,
    site: &Site,
    paths: &[String],
) -> Result<(), IsolationError> {
    if !workspaces.has_repository(site).await?
        || config_value(workspaces, site, MARKER).await?.is_none()
    {
        return Ok(());
    }
    for path in paths {
        if files::probe(site, path).await? != Found::Missing {
            continue;
        }
        let listed = workspaces
            .git(site, "ls-files", &[
                "--literal-pathspecs",
                "ls-files",
                "-v",
                "--",
                path,
            ])
            .await?;
        // `S` is the tag of a skip-worktree entry.
        if !listed.starts_with("S ") {
            continue;
        }
        set_skip_worktree(workspaces, site, path, "--no-skip-worktree").await?;
        workspaces
            .git(site, "checkout", &[
                "--literal-pathspecs",
                "checkout",
                "-q",
                "--",
                path,
            ])
            .await?;
    }
    Ok(())
}

/// Whether the repository at `site` tracks `path`. A workspace with no
/// repository tracks nothing; a Git command that fails is an error.
pub async fn is_tracked(
    workspaces: &RunWorkspaces,
    site: &Site,
    path: &str,
) -> Result<bool, CheckpointError> {
    if !workspaces.has_repository(site).await? {
        return Ok(false);
    }
    let listed = workspaces
        .git(site, "ls-files", &[
            "--literal-pathspecs",
            "ls-files",
            "--",
            path,
        ])
        .await?;
    Ok(!listed.is_empty())
}

async fn set_skip_worktree(
    workspaces: &RunWorkspaces,
    site: &Site,
    path: &str,
    flag: &str,
) -> Result<(), CheckpointError> {
    workspaces
        .git(site, "update-index", &["update-index", flag, "--", path])
        .await
        .map(drop)
}

/// The repository's effective setting of `key` as written, `None` also for a
/// key with no value. Read from the whole list, so that an unset key and a
/// failed read are told apart.
async fn config_value(
    workspaces: &RunWorkspaces,
    site: &Site,
    key: &str,
) -> Result<Option<String>, CheckpointError> {
    let listed = workspaces
        .git(site, "config", &["config", "--list", "-z"])
        .await?;
    Ok(listed
        .split('\0')
        .rev()
        .filter_map(|entry| entry.split_once('\n'))
        .filter(|(name, _)| name.eq_ignore_ascii_case(key))
        .map(|(_, value)| value.to_string())
        .next())
}

/// Before 2.36 Git ignores a new file at a skip-worktree path, and the run's
/// own work there would be lost.
async fn require_reappearing_files(
    workspaces: &RunWorkspaces,
    site: &Site,
) -> Result<(), IsolationError> {
    let version = workspaces.git(site, "version", &["version"]).await?;
    let mut numbers = version
        .split_whitespace()
        .nth(2)
        .unwrap_or_default()
        .split('.')
        .map(|part| part.parse::<u32>().unwrap_or(0));
    let found = (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0));
    if found >= (2, 36) {
        Ok(())
    } else {
        Err(IsolationError::GitTooOld)
    }
}

/// Turn sparse-checkout mode on with every path included. Refuses, changing
/// nothing, when the mode is on and Fabro did not turn it on.
async fn enter_sparse_mode(workspaces: &RunWorkspaces, site: &Site) -> Result<(), IsolationError> {
    // Git itself reads the setting, since it has many forms of true. The
    // default tells an unset key from a failed read.
    let enabled = workspaces
        .git(site, "config", &[
            "config",
            "--type=bool",
            "--default=false",
            "--get",
            "core.sparseCheckout",
        ])
        .await?;
    let ours = config_value(workspaces, site, MARKER).await?;
    if enabled == "true" && ours.is_none() {
        return Err(IsolationError::SparseCheckoutInUse);
    }
    let patterns = workspaces
        .git(site, "rev-parse", &[
            "rev-parse",
            "--git-path",
            "info/sparse-checkout",
        ])
        .await?;
    write_patterns(site, &patterns).await?;
    for (key, value) in [
        (MARKER, "true"),
        ("core.sparseCheckout", "true"),
        ("core.sparseCheckoutCone", "false"),
    ] {
        workspaces
            .git(site, "config", &["config", key, value])
            .await?;
    }
    Ok(())
}

async fn write_patterns(site: &Site, path: &str) -> Result<(), IsolationError> {
    match site {
        Site::Host(root) => {
            let path = root.join(path);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .await
                    .map_err(IsolationError::Patterns)?;
            }
            fs::write(path, "/*\n")
                .await
                .map_err(IsolationError::Patterns)
        }
        Site::Sandbox(env) => {
            let output = RunWorkspaces::run_sandbox(
                env,
                "sh",
                &[
                    "-c",
                    r#"mkdir -p "$(dirname "$1")" && printf '/*\n' > "$1""#,
                    "sh",
                    path,
                ],
                "write sparse-checkout patterns",
                &[],
                std::time::Duration::from_mins(1),
            )
            .await?;
            if output.success {
                Ok(())
            } else {
                Err(IsolationError::File(FileError::Refused))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use fabro_checkpoint::author::GitAuthor;
    use fabro_types::settings::run::RunCheckpointSettings;
    use tokio::process::Command;

    use super::*;
    use crate::checkpoint::CheckpointKey;

    const WORKSPACE: &str = "invocation-0-scope-0";

    async fn git(path: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .current_dir(path)
            .output()
            .await
            .expect("git runs");
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    struct Fixture {
        _root:      tempfile::TempDir,
        workspaces: RunWorkspaces,
        site:       Site,
        path:       std::path::PathBuf,
    }

    async fn fixture() -> Fixture {
        let root = tempfile::tempdir().expect("a temp dir");
        let workspaces = RunWorkspaces::new(
            root.path().to_path_buf(),
            "run-1".to_string(),
            GitAuthor::default(),
            &RunCheckpointSettings::default(),
        );
        let path = workspaces.workspace_path(WORKSPACE);
        fs::create_dir_all(path.join("tasks"))
            .await
            .expect("the workspace");
        fs::write(path.join("tasks/plan.md"), "old plan\n")
            .await
            .expect("the plan");
        fs::write(path.join("code.rs"), "fn main() {}\n")
            .await
            .expect("code");
        git(&path, &["init", "-q"]).await;
        git(&path, &["add", "."]).await;
        git(&path, &["commit", "-q", "-m", "initial"]).await;
        let site = workspaces.host(WORKSPACE);
        Fixture {
            _root: root,
            workspaces,
            site,
            path,
        }
    }

    fn old_plan() -> Vec<(String, BlobHash)> {
        vec![("tasks/plan.md".to_string(), BlobHash::new(b"old plan\n"))]
    }

    async fn checkpoint(fixture: &Fixture, firing: u64) -> String {
        let key = CheckpointKey {
            execution: 0,
            firing,
            attempt: 1,
        };
        fixture
            .workspaces
            .commit(&fixture.site, WORKSPACE, key, "n", "success")
            .await
            .expect("the checkpoint")
            .sha
    }

    #[tokio::test]
    async fn a_hidden_file_leaves_the_tree_but_stays_in_every_checkpoint() {
        let fixture = fixture().await;

        hide(&fixture.workspaces, &fixture.site, &old_plan())
            .await
            .expect("hidden");

        assert!(!fixture.path.join("tasks/plan.md").exists());
        assert_eq!(git(&fixture.path, &["status", "--porcelain"]).await, "");
        let sha = checkpoint(&fixture, 1).await;
        assert_eq!(
            git(&fixture.path, &["show", &format!("{sha}:tasks/plan.md")]).await,
            "old plan"
        );
    }

    /// `git add` refuses a pathspec that matches hidden files only.
    #[tokio::test]
    async fn a_checkpoint_works_when_every_versioned_file_is_hidden() {
        let fixture = fixture().await;
        let mut files = old_plan();
        files.push(("code.rs".to_string(), BlobHash::new(b"fn main() {}\n")));
        hide(&fixture.workspaces, &fixture.site, &files)
            .await
            .expect("hidden");
        // The first checkpoint creates the run branch, which brings the files
        // back; they are hidden again before the next node.
        checkpoint(&fixture, 1).await;
        hide(&fixture.workspaces, &fixture.site, &files)
            .await
            .expect("hidden again");

        let sha = checkpoint(&fixture, 2).await;

        assert_eq!(
            git(&fixture.path, &["ls-tree", "-r", "--name-only", &sha]).await,
            "code.rs\ntasks/plan.md"
        );
    }

    #[tokio::test]
    async fn a_new_file_at_a_hidden_path_is_committed() {
        let fixture = fixture().await;
        hide(&fixture.workspaces, &fixture.site, &old_plan())
            .await
            .expect("hidden");

        fs::create_dir_all(fixture.path.join("tasks"))
            .await
            .expect("the directory");
        fs::write(fixture.path.join("tasks/plan.md"), "new plan\n")
            .await
            .expect("the new plan");

        let sha = checkpoint(&fixture, 1).await;
        assert_eq!(
            git(&fixture.path, &["show", &format!("{sha}:tasks/plan.md")]).await,
            "new plan"
        );
    }

    #[tokio::test]
    async fn hiding_again_restores_the_isolation_after_a_reset_and_a_checkout() {
        let fixture = fixture().await;
        hide(&fixture.workspaces, &fixture.site, &old_plan())
            .await
            .expect("hidden");

        git(&fixture.path, &["reset", "-q", "--hard", "HEAD"]).await;
        git(&fixture.path, &["checkout", "-q", "-B", "other"]).await;
        assert!(
            fixture.path.join("tasks/plan.md").exists(),
            "Git brings the file back"
        );

        hide(&fixture.workspaces, &fixture.site, &old_plan())
            .await
            .expect("hidden again");
        assert!(!fixture.path.join("tasks/plan.md").exists());
        assert_eq!(git(&fixture.path, &["status", "--porcelain"]).await, "");
    }

    /// Every form Git reads as true counts, a key with no value too.
    #[tokio::test]
    async fn a_project_with_its_own_sparse_checkout_is_left_alone() {
        for setting in [
            "sparseCheckout = true",
            "sparseCheckout = 1",
            "sparseCheckout = yes",
            "sparseCheckout = On",
            "sparseCheckout",
        ] {
            let fixture = fixture().await;
            let config = fixture.path.join(".git/config");
            let before = fs::read_to_string(&config).await.expect("the config");
            fs::write(&config, format!("{before}[core]\n\t{setting}\n"))
                .await
                .expect("the setting");

            let result = hide(&fixture.workspaces, &fixture.site, &old_plan()).await;

            assert!(
                matches!(result, Err(IsolationError::SparseCheckoutInUse)),
                "{setting}: {result:?}"
            );
            assert!(fixture.path.join("tasks/plan.md").exists(), "{setting}");
            assert_eq!(
                git(&fixture.path, &["ls-files", "-v", "tasks/plan.md"]).await,
                "H tasks/plan.md",
                "{setting}"
            );
        }
    }

    #[tokio::test]
    async fn a_sparse_checkout_turned_off_does_not_stop_the_hiding() {
        for value in ["false", "0", "no", "off"] {
            let fixture = fixture().await;
            git(&fixture.path, &["config", "core.sparseCheckout", value]).await;

            hide(&fixture.workspaces, &fixture.site, &old_plan())
                .await
                .expect(value);

            assert!(!fixture.path.join("tasks/plan.md").exists(), "{value}");
        }
    }
}
