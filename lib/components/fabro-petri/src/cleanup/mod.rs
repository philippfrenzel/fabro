//! The mandatory cleanup of a run's workspace before its first node works in
//! it: temporary outputs a finished run left behind are taken out of the
//! active view, and anything that cannot be proven stale stays where it is
//! and blocks the run.
//!
//! - [`inventory`]: which files a decision is about;
//! - [`classify`]: the decision about each of them, changing nothing;
//! - [`files`]: reading and removing single workspace files, on the host or
//!   in a sandbox, without following symlinks;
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
            IsolationError::Git(_) | IsolationError::Patterns(_) | IsolationError::File(_) => {
                CleanupReason::CheckFailed
            }
        };
        decision
            .entries
            .push(classify::unclear(".", reason, None));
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
        "workspace cleanup blocked the run: {}. Commit, move or remove these files, then start \
         the run again",
        files.join(", ")
    )
}
