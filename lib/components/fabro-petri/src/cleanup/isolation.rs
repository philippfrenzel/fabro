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
const MARKER: &str = "fabro.cleanupSparse";

/// Why a file could not be hidden.
#[derive(Debug, thiserror::Error)]
pub enum IsolationError {
    #[error("the project uses sparse checkout itself, so a versioned file cannot be hidden")]
    SparseCheckoutInUse,
    #[error("the workspace's Git settings could not be prepared")]
    Git(#[from] CheckpointError),
    #[error("the workspace's sparse-checkout patterns could not be written")]
    Patterns(#[source] std::io::Error),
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
        enter_sparse_mode(workspaces, site).await?;
    }
    for (path, fingerprint) in files {
        if tracked.contains(&path.as_str()) {
            workspaces
                .git(site, "update-index", &[
                    "update-index",
                    "--skip-worktree",
                    "--",
                    path,
                ])
                .await?;
        }
        files::remove_unchanged(site, path, *fingerprint).await?;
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
    let marked = workspaces
        .git_status(site, "config", &["config", "--get", MARKER])
        .await?;
    if marked.is_none() {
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
        workspaces
            .git(site, "update-index", &[
                "update-index",
                "--no-skip-worktree",
                "--",
                path,
            ])
            .await?;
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

/// Whether the repository at `site` tracks `path`.
pub async fn is_tracked(
    workspaces: &RunWorkspaces,
    site: &Site,
    path: &str,
) -> Result<bool, CheckpointError> {
    Ok(workspaces
        .git_status(site, "ls-files", &[
            "--literal-pathspecs",
            "ls-files",
            "--error-unmatch",
            "--",
            path,
        ])
        .await?
        .is_some())
}

/// Turn sparse-checkout mode on with every path included. Refuses, changing
/// nothing, when the mode is on and Fabro did not turn it on.
async fn enter_sparse_mode(
    workspaces: &RunWorkspaces,
    site: &Site,
) -> Result<(), IsolationError> {
    let enabled = workspaces
        .git_status(site, "config", &[
            "config",
            "--bool",
            "--get",
            "core.sparseCheckout",
        ])
        .await?;
    let ours = workspaces
        .git_status(site, "config", &["config", "--get", MARKER])
        .await?;
    if enabled.as_deref() == Some("true") && ours.is_none() {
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
                std::time::Duration::from_secs(60),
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

    #[expect(
        clippy::disallowed_methods,
        reason = "the tests read the workspace's history with git"
    )]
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

    #[tokio::test]
    async fn a_project_with_its_own_sparse_checkout_is_left_alone() {
        let fixture = fixture().await;
        git(&fixture.path, &["config", "core.sparseCheckout", "true"]).await;

        let result = hide(&fixture.workspaces, &fixture.site, &old_plan()).await;

        assert!(
            matches!(result, Err(IsolationError::SparseCheckoutInUse)),
            "{result:?}"
        );
        assert!(fixture.path.join("tasks/plan.md").exists());
        assert_eq!(
            git(&fixture.path, &["ls-files", "-v", "tasks/plan.md"]).await,
            "H tasks/plan.md"
        );
    }
}
