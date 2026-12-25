//! The mandatory cleanup of a run's workspace before its first node works in
//! it: temporary outputs a finished run left behind are taken out of the
//! active view, and anything that cannot be proven stale stays where it is
//! and blocks the run.
//!
//! - [`inventory`]: which files a decision is about;
//! - [`files`]: reading and removing single workspace files, on the host or
//!   in a sandbox, without following symlinks;
//! - [`isolation`]: hiding a versioned file from the working tree without a
//!   deletion in the project's history;
//! - [`register`]: the outputs a run leaves, which later runs may hide;
//! - [`provenance`]: which finished runs of the project wrote a file.

pub mod files;
pub mod inventory;
pub mod isolation;
pub mod provenance;
pub mod register;

use std::path::Path;

use fabro_store::platform_records::{CleanupCategory, CleanupEntry, CleanupReason};

use fabro_types::BlobHash;

use self::files::Found;
use crate::checkpoint::{RunWorkspaces, Site};

/// The failure class of a run whose workspace cleanup did not release: no
/// node works, nothing is committed and nothing is pushed.
pub const CLEANUP_BLOCKED_CLASS: &str = "cleanup_blocked";

/// The workspace one decision is about.
pub struct Workspace<'a> {
    pub workspaces: &'a RunWorkspaces,
    pub site:       &'a Site,
    /// Temporary outputs the run declares beside the known paths.
    pub declared:   &'a [String],
    /// Whether the workspace's `git` is Fabro's to ask: it is not in a
    /// sandbox with no repository of the run, whose image may lack `git`.
    pub git:        bool,
    /// The local folder a fresh run was started from. The workspace is a
    /// clone of its `HEAD`, so what is uncommitted there never arrives: the
    /// folder is read, never changed, and its changes block in the
    /// workspace's place.
    pub folder:     Option<&'a Path>,
}

/// Decide about every candidate of the workspace, changing nothing. A
/// failed check is an unclear entry, never a released workspace.
pub async fn inspect(workspace: &Workspace<'_>) -> Vec<CleanupEntry> {
    let mut entries = Vec::new();
    for (path, found) in inventory::inventory(workspace.site, workspace.declared).await {
        let mut fingerprint = None;
        let reason = match found {
            Ok(Found::File(content)) => {
                fingerprint = Some(BlobHash::new(&content));
                CleanupReason::NoProvenance
            }
            Ok(Found::Unsafe) => CleanupReason::UnsafePath,
            Ok(Found::Missing) => continue,
            Err(_) => CleanupReason::CheckFailed,
        };
        entries.push(CleanupEntry {
            fingerprint,
            ..unclear(&path, reason)
        });
    }
    let folder = workspace.folder.map(|path| Site::Host(path.to_path_buf()));
    let dirty_site = folder
        .as_ref()
        .or_else(|| workspace.git.then_some(workspace.site));
    if let Some(site) = dirty_site {
        match workspace.workspaces.changed_paths(site).await {
            Ok(changed) => {
                for path in changed {
                    if !entries.iter().any(|entry| entry.path == safe(&path)) {
                        entries.push(unclear(&path, CleanupReason::UncommittedChanges));
                    }
                }
            }
            Err(_) => entries.push(unclear(".", CleanupReason::CheckFailed)),
        }
    }
    entries
}

/// A path as records and logs may name it: nothing secret-like in it.
#[must_use]
pub fn safe(path: &str) -> String {
    fabro_redact::redact_string(path)
}

fn unclear(path: &str, reason: CleanupReason) -> CleanupEntry {
    CleanupEntry {
        path: safe(path),
        category: CleanupCategory::Unclear,
        source_run: None,
        reason,
        fingerprint: None,
    }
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
