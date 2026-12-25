//! The mandatory cleanup of a run's workspace before its first node works in
//! it: temporary outputs a finished run left behind are taken out of the
//! active view, and anything that cannot be proven stale stays where it is
//! and blocks the run.
//!
//! - [`inventory`]: which files a decision is about;
//! - [`classify`]: the decision about each of them, changing nothing;
//! - [`files`]: reading and removing single workspace files, on the host or in
//!   a sandbox, without following symlinks;
//! - [`isolation`]: hiding a versioned file from the working tree without a
//!   deletion in the project's history;
//! - [`register`]: the outputs a run leaves, which later runs may hide;
//! - [`provenance`]: which finished runs of the project wrote a file.

pub mod classify;
pub mod files;
pub mod inventory;
pub mod isolation;
pub mod provenance;
pub mod register;

use fabro_store::platform_records::{CleanupCategory, CleanupEntry, CleanupReason};
use fabro_types::BlobHash;
use fabro_util::error::collect_chain;
use tracing::warn;

pub use self::classify::Workspace;
use self::files::Found;
use self::isolation::IsolationError;
use crate::checkpoint::{RunWorkspaces, Site};

/// The failure class of a run whose workspace cleanup did not release: no
/// node works, nothing is committed and nothing is pushed.
pub const CLEANUP_BLOCKED_CLASS: &str = "cleanup_blocked";

/// Check the whole inventory, then hide what is proven stale, only when
/// nothing is unclear. The entries are what happened.
pub async fn decide(workspace: &Workspace<'_>) -> Vec<CleanupEntry> {
    let paths: Vec<String> = inventory::candidate_paths(workspace.declared)
        .into_iter()
        .collect();
    if let Err(error) = isolation::reveal(workspace.workspaces, workspace.site, &paths).await {
        warn!(
            error = %safe(&collect_chain(&error).join(": ")),
            "files an earlier check hid could not be brought back"
        );
        return vec![classify::unclear(".", CleanupReason::CheckFailed, None)];
    }
    let mut decision = classify::classify(workspace).await;
    let blocked = decision
        .entries
        .iter()
        .any(|entry| entry.category == CleanupCategory::Unclear);
    if blocked {
        return decision.entries;
    }
    if let Err(error) = isolation::hide(workspace.workspaces, workspace.site, &decision.stale).await
    {
        let reason = match error {
            IsolationError::SparseCheckoutInUse => CleanupReason::SparseCheckout,
            IsolationError::Git(_)
            | IsolationError::Patterns(_)
            | IsolationError::GitTooOld
            | IsolationError::File(_) => CleanupReason::CheckFailed,
        };
        warn!(
            error = %safe(&collect_chain(&error).join(": ")),
            "stale files could not be hidden"
        );
        // What did leave the tree before the failure is recorded as gone.
        // The entry's own path may be redacted, so the real one is probed.
        let stale_entries = decision
            .entries
            .iter_mut()
            .filter(|entry| entry.reason == CleanupReason::Stale);
        for (entry, (path, _)) in stale_entries.zip(&decision.stale) {
            if matches!(files::probe(workspace.site, path).await, Ok(Found::Missing)) {
                entry.category = CleanupCategory::Removed;
            }
        }
        decision.entries.push(classify::unclear(".", reason, None));
        return decision.entries;
    }
    for entry in &mut decision.entries {
        if entry.reason == CleanupReason::Stale {
            entry.category = CleanupCategory::Removed;
        }
    }
    decision.entries
}

/// Hide again whichever of `hidden` Git brought back with its old content:
/// a `reset --hard` or a `checkout` restores them. Other content at the path
/// is the run's own and stays.
pub async fn renew(
    workspaces: &RunWorkspaces,
    site: &Site,
    hidden: &[(String, BlobHash)],
) -> Result<(), IsolationError> {
    let mut back = Vec::new();
    for (path, fingerprint) in hidden {
        match files::probe(site, path).await? {
            Found::File(content) if BlobHash::new(&content) == *fingerprint => {
                back.push((path.clone(), *fingerprint));
            }
            Found::File(_) | Found::Missing | Found::Unsafe => {}
        }
    }
    isolation::hide(workspaces, site, &back).await
}

/// A path as records and logs may name it: nothing secret-like in it.
#[must_use]
pub fn safe(path: &str) -> String {
    fabro_redact::redact_string(path)
}

/// The one-line message of a blocked run: the files and the next step.
#[must_use]
pub fn blocked_message(entries: &[CleanupEntry]) -> String {
    let files: Vec<String> = entries
        .iter()
        .filter(|entry| entry.category == CleanupCategory::Unclear)
        .map(|entry| format!("{} ({})", entry.path, entry.reason))
        .collect();
    format!(
        "workspace cleanup blocked the run: {}. Commit or stash your own uncommitted changes, \
         finish the runs still working, move or remove the other files, then start the run again",
        files.join(", ")
    )
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::disallowed_methods,
        reason = "the tests build and read their workspaces directly"
    )]

    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};

    use async_trait::async_trait;
    use fabro_checkpoint::author::GitAuthor;
    use fabro_types::settings::run::RunCheckpointSettings;
    use fabro_types::{PlanningFile, PlanningFileProvenance, PlanningProducer, RunId};
    use tokio::fs;
    use tokio::process::Command;

    use super::provenance::{Provenance, ProvenanceError};
    use super::*;

    const WORKSPACE: &str = "invocation-0-scope-0";

    /// Every asked file is an ended run's unchanged, archived output. It can
    /// fail to answer once, or change a file while answering.
    #[derive(Default)]
    struct Finished {
        down:    AtomicBool,
        rewrite: Option<PathBuf>,
    }

    #[async_trait]
    impl Provenance for Finished {
        async fn lookup(
            &self,
            _run_id: &RunId,
            files: &[PlanningFile],
        ) -> Result<Vec<PlanningFileProvenance>, ProvenanceError> {
            if self.down.swap(false, Ordering::SeqCst) {
                return Err(ProvenanceError::Api(anyhow::anyhow!("unavailable")));
            }
            if let Some(path) = &self.rewrite {
                fs::write(path, "changed meanwhile\n")
                    .await
                    .expect("the file is rewritten");
            }
            Ok(files
                .iter()
                .map(|file| PlanningFileProvenance {
                    path:          file.path.clone(),
                    producers:     vec![PlanningProducer {
                        run_id:   RunId::new(),
                        ended:    true,
                        issue:    None,
                        archived: true,
                    }],
                    other_content: false,
                })
                .collect())
        }
    }

    struct Fixture {
        _root:      tempfile::TempDir,
        workspaces: RunWorkspaces,
        site:       Site,
        path:       PathBuf,
    }

    impl Fixture {
        /// A repository holding `tasks/plan.md` and `tasks/todo.md`.
        async fn new() -> Self {
            let root = tempfile::tempdir().expect("a temp dir");
            let workspaces = RunWorkspaces::new(
                root.path().to_path_buf(),
                "run-1".to_string(),
                GitAuthor::default(),
                &RunCheckpointSettings::default(),
            );
            let path = workspaces.workspace_path(WORKSPACE);
            std::fs::create_dir_all(path.join("tasks")).expect("the workspace");
            std::fs::write(path.join("tasks/plan.md"), "old plan\n").expect("the plan");
            std::fs::write(path.join("tasks/todo.md"), "old todo\n").expect("the list");
            git(&path, &["init", "-q"]).await;
            git(&path, &["add", "."]).await;
            git(&path, &["commit", "-q", "-m", "initial"]).await;
            let site = workspaces.host(WORKSPACE);
            Self {
                _root: root,
                workspaces,
                site,
                path,
            }
        }

        async fn decide(&self, provenance: &Finished) -> Vec<CleanupEntry> {
            self.decide_declaring(provenance, &[]).await
        }

        async fn decide_declaring(
            &self,
            provenance: &Finished,
            declared: &[String],
        ) -> Vec<CleanupEntry> {
            decide(&Workspace {
                run_id: RunId::new(),
                workspaces: &self.workspaces,
                site: &self.site,
                declared,
                git: true,
                folder: None,
                provenance: Some(provenance),
            })
            .await
        }

        fn read(&self, path: &str) -> Option<String> {
            std::fs::read_to_string(self.path.join(path)).ok()
        }
    }

    async fn git(path: &std::path::Path, args: &[&str]) -> String {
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

    fn categories(entries: &[CleanupEntry]) -> Vec<(&str, CleanupCategory, CleanupReason)> {
        entries
            .iter()
            .map(|entry| (entry.path.as_str(), entry.category, entry.reason))
            .collect()
    }

    fn removed(path: &str) -> (&str, CleanupCategory, CleanupReason) {
        (path, CleanupCategory::Removed, CleanupReason::Stale)
    }

    /// A check that hid some files and never recorded it is made again from
    /// the whole set, so nothing hidden is forgotten.
    #[tokio::test]
    async fn a_repeated_check_finds_what_an_unrecorded_one_hid() {
        let fixture = Fixture::new().await;
        let both = [removed("tasks/plan.md"), removed("tasks/todo.md")];

        let first = fixture.decide(&Finished::default()).await;
        let second = fixture.decide(&Finished::default()).await;

        assert_eq!(categories(&first), both);
        assert_eq!(categories(&second), both);
        assert_eq!(fixture.read("tasks/plan.md"), None);
        assert_eq!(git(&fixture.path, &["status", "--porcelain"]).await, "");
    }

    #[tokio::test]
    async fn a_failed_lookup_changes_nothing_and_the_next_check_succeeds() {
        let fixture = Fixture::new().await;
        let provenance = Finished {
            down: AtomicBool::new(true),
            ..Finished::default()
        };

        let failed = fixture.decide(&provenance).await;
        assert!(
            failed
                .iter()
                .all(|entry| entry.reason == CleanupReason::CheckFailed),
            "{failed:?}"
        );
        assert_eq!(fixture.read("tasks/plan.md").as_deref(), Some("old plan\n"));

        let retried = fixture.decide(&provenance).await;
        assert_eq!(categories(&retried), [
            removed("tasks/plan.md"),
            removed("tasks/todo.md")
        ]);
    }

    #[tokio::test]
    async fn an_unwritable_git_directory_blocks_and_works_once_repaired() {
        let fixture = Fixture::new().await;
        let info = fixture.path.join(".git/info");
        std::fs::create_dir_all(&info).expect("the directory");
        let mode = |bits| {
            std::fs::set_permissions(&info, std::fs::Permissions::from_mode(bits))
                .expect("permissions");
        };
        mode(0o500);

        let failed = fixture.decide(&Finished::default()).await;
        mode(0o755);

        assert!(
            failed
                .iter()
                .any(|entry| entry.category == CleanupCategory::Unclear),
            "{failed:?}"
        );
        assert_eq!(fixture.read("tasks/plan.md").as_deref(), Some("old plan\n"));
        assert_eq!(fixture.decide(&Finished::default()).await.len(), 2);
        assert_eq!(fixture.read("tasks/plan.md"), None);
    }

    #[tokio::test]
    async fn a_file_changed_between_the_check_and_the_removal_stays() {
        let fixture = Fixture::new().await;
        let provenance = Finished {
            rewrite: Some(fixture.path.join("tasks/plan.md")),
            ..Finished::default()
        };

        let entries = fixture.decide(&provenance).await;

        assert!(
            entries
                .iter()
                .any(|entry| entry.category == CleanupCategory::Unclear),
            "{entries:?}"
        );
        assert_eq!(
            fixture.read("tasks/plan.md").as_deref(),
            Some("changed meanwhile\n")
        );
        assert!(
            git(&fixture.path, &["status", "--porcelain"])
                .await
                .contains("tasks/plan.md"),
            "the change stays visible to Git"
        );
    }

    #[tokio::test]
    async fn a_link_or_a_directory_at_a_candidate_path_blocks() {
        let fixture = Fixture::new().await;
        let outside = tempfile::tempdir().expect("a temp dir");
        let target = outside.path().join("kept.md");
        std::fs::write(&target, "kept\n").expect("a file");
        symlink(&target, fixture.path.join("tasks/review.md")).expect("a symlink");
        std::fs::create_dir(fixture.path.join("tasks/docs.md")).expect("a directory");
        git(&fixture.path, &["add", "."]).await;
        git(&fixture.path, &["commit", "-q", "-m", "link"]).await;

        let entries = fixture.decide(&Finished::default()).await;

        assert!(
            entries.iter().any(|entry| entry.path == "tasks/review.md"
                && entry.reason == CleanupReason::UnsafePath),
            "{entries:?}"
        );
        assert!(
            entries
                .iter()
                .any(|entry| entry.path == "tasks/docs.md"
                    && entry.reason == CleanupReason::UnsafePath),
            "{entries:?}"
        );
        assert_eq!(std::fs::read_to_string(&target).expect("kept"), "kept\n");
        assert_eq!(fixture.read("tasks/plan.md").as_deref(), Some("old plan\n"));
    }

    #[tokio::test]
    async fn neither_contents_nor_secret_names_reach_the_record_or_the_message() {
        let secret = "ghp_R7kQ2mXv9TnB4cLpW8sZyH3dFgJ6aE1uVo5i";
        let fixture = Fixture::new().await;
        std::fs::write(fixture.path.join("tasks/plan.md"), format!("{secret}\n"))
            .expect("the plan");
        std::fs::write(fixture.path.join(format!("{secret}.txt")), "x").expect("a file");

        let entries = fixture.decide(&Finished::default()).await;

        let record = serde_json::to_string(&entries).expect("serializes");
        assert!(!record.contains(secret), "{record}");
        assert!(!blocked_message(&entries).contains(secret));
    }

    /// A failing Git command is not the answer "not versioned": nothing is
    /// removed on it.
    #[tokio::test]
    async fn a_repository_git_cannot_read_keeps_every_file() {
        let fixture = Fixture::new().await;
        std::fs::write(fixture.path.join(".git/config"), "[broken\n").expect("the config");

        let entries = fixture.decide(&Finished::default()).await;

        assert!(
            entries
                .iter()
                .any(|entry| entry.category == CleanupCategory::Unclear),
            "{entries:?}"
        );
        assert_eq!(fixture.read("tasks/plan.md").as_deref(), Some("old plan\n"));
        assert_eq!(fixture.read("tasks/todo.md").as_deref(), Some("old todo\n"));
    }

    #[tokio::test]
    async fn a_removal_that_fails_halfway_is_recorded_as_it_happened() {
        let fixture = Fixture::new().await;
        let provenance = Finished {
            rewrite: Some(fixture.path.join("tasks/todo.md")),
            ..Finished::default()
        };

        let entries = fixture.decide(&provenance).await;

        assert_eq!(fixture.read("tasks/plan.md"), None);
        assert!(
            entries
                .iter()
                .any(|entry| entry.path == "tasks/plan.md"
                    && entry.category == CleanupCategory::Removed),
            "{entries:?}"
        );
        assert!(
            entries
                .iter()
                .any(|entry| entry.path == "tasks/todo.md"
                    && entry.category != CleanupCategory::Removed),
            "{entries:?}"
        );
    }

    /// The record names a secret-like path redacted, but what happened to the
    /// file is read off the real one.
    #[tokio::test]
    async fn a_failed_removal_is_not_recorded_as_done_for_a_redacted_path() {
        let path = "notes/ghp_R7kQ2mXv9TnB4cLpW8sZyH3dFgJ6aE1uVo5i.md";
        let fixture = Fixture::new().await;
        std::fs::create_dir(fixture.path.join("notes")).expect("a directory");
        std::fs::write(fixture.path.join(path), "old notes\n").expect("the notes");
        git(&fixture.path, &["add", "."]).await;
        git(&fixture.path, &["commit", "-q", "-m", "notes"]).await;
        git(&fixture.path, &["config", "core.sparseCheckout", "true"]).await;

        let entries = fixture
            .decide_declaring(&Finished::default(), &[path.to_string()])
            .await;

        assert_eq!(fixture.read(path).as_deref(), Some("old notes\n"));
        assert_eq!(categories(&entries), [
            (
                safe(path).as_str(),
                CleanupCategory::Kept,
                CleanupReason::Stale
            ),
            ("tasks/plan.md", CleanupCategory::Kept, CleanupReason::Stale),
            ("tasks/todo.md", CleanupCategory::Kept, CleanupReason::Stale),
            (".", CleanupCategory::Unclear, CleanupReason::SparseCheckout),
        ]);
    }
}
