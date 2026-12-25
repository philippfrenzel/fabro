//! The decision about every candidate of a workspace, taken before anything
//! changes.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use fabro_store::platform_records::{CleanupCategory, CleanupEntry, CleanupReason};
use fabro_types::{BlobHash, PlanningFile, PlanningFileProvenance, RunId};

use super::files::Found;
use super::provenance::Provenance;
use super::{inventory, safe};
use crate::checkpoint::{RunWorkspaces, Site};

/// The workspace one decision is about.
pub struct Workspace<'a> {
    pub run_id:     RunId,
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
    /// Who wrote what; `None` proves nothing stale.
    pub provenance: Option<&'a dyn Provenance>,
}

/// What the check found, with nothing changed yet.
pub struct Classification {
    /// The unclear entries, then the stale ones as kept.
    pub entries: Vec<CleanupEntry>,
    /// The files proven stale, removable once no entry is unclear.
    pub stale:   Vec<(String, BlobHash)>,
}

/// Decide about every candidate. A failed check is an unclear entry, never a
/// released workspace.
pub async fn classify(workspace: &Workspace<'_>) -> Classification {
    let mut entries = Vec::new();
    let changed = changed_paths(workspace, &mut entries).await;
    let mut asked = Vec::new();
    for (path, found) in inventory::inventory(workspace.site, workspace.declared).await {
        match found {
            Ok(Found::File(content)) => {
                let fingerprint = BlobHash::new(&content);
                if changed.contains(&path) {
                    entries.push(unclear(
                        &path,
                        CleanupReason::UncommittedChanges,
                        Some(fingerprint),
                    ));
                } else {
                    asked.push(PlanningFile { path, fingerprint });
                }
            }
            Ok(Found::Unsafe) => entries.push(unclear(&path, CleanupReason::UnsafePath, None)),
            Ok(Found::Missing) => {}
            Err(_) => entries.push(unclear(&path, CleanupReason::CheckFailed, None)),
        }
    }
    let listed: HashSet<String> = entries.iter().map(|entry| entry.path.clone()).collect();
    let asked_paths: HashSet<&str> = asked.iter().map(|file| file.path.as_str()).collect();
    let mut other: Vec<&String> = changed
        .iter()
        .filter(|path| !asked_paths.contains(path.as_str()) && !listed.contains(&safe(path)))
        .collect();
    other.sort();
    for path in other {
        entries.push(unclear(path, CleanupReason::UncommittedChanges, None));
    }

    let mut stale = Vec::new();
    for (file, answer) in asked.iter().zip(ask(workspace, &asked).await) {
        match answer.map(|answer| judge(&answer)) {
            Ok(Ok(producer)) => {
                stale.push((file.path.clone(), file.fingerprint));
                entries.push(CleanupEntry {
                    path:        safe(&file.path),
                    category:    CleanupCategory::Kept,
                    source_run:  Some(producer),
                    reason:      CleanupReason::Stale,
                    fingerprint: Some(file.fingerprint),
                });
            }
            Ok(Err((reason, source_run))) => entries.push(CleanupEntry {
                source_run,
                ..unclear(&file.path, reason, Some(file.fingerprint))
            }),
            Err(reason) => {
                entries.push(unclear(&file.path, reason, Some(file.fingerprint)));
            }
        }
    }
    Classification { entries, stale }
}

/// The uncommitted paths that block: the source folder's for a folder run,
/// else the workspace's own.
async fn changed_paths(
    workspace: &Workspace<'_>,
    entries: &mut Vec<CleanupEntry>,
) -> HashSet<String> {
    let changed = match workspace.folder {
        Some(folder) => {
            workspace
                .workspaces
                .changed_paths(&Site::Host(folder.to_path_buf()), true)
                .await
        }
        None if workspace.git => {
            workspace
                .workspaces
                .changed_paths(workspace.site, false)
                .await
        }
        None => return HashSet::new(),
    };
    match changed {
        Ok(changed) => changed.into_iter().collect(),
        Err(_) => {
            entries.push(unclear(".", CleanupReason::CheckFailed, None));
            HashSet::new()
        }
    }
}

/// The provenance of each asked file, or why it is unknown.
async fn ask(
    workspace: &Workspace<'_>,
    files: &[PlanningFile],
) -> Vec<Result<PlanningFileProvenance, CleanupReason>> {
    let all = |reason| files.iter().map(|_| Err(reason)).collect();
    let Some(provenance) = workspace.provenance else {
        return all(CleanupReason::NoProvenance);
    };
    if files.is_empty() {
        return Vec::new();
    }
    let Ok(answers) = provenance.lookup(&workspace.run_id, files).await else {
        return all(CleanupReason::CheckFailed);
    };
    let mut answers: HashMap<String, PlanningFileProvenance> = answers
        .into_iter()
        .map(|answer| (answer.path.clone(), answer))
        .collect();
    files
        .iter()
        .map(|file| {
            answers
                .remove(&file.path)
                .ok_or(CleanupReason::CheckFailed)
        })
        .collect()
}

/// Stale, with the run that wrote it, only when every run that claims the
/// content has ended and one of them still holds it.
fn judge(answer: &PlanningFileProvenance) -> Result<RunId, (CleanupReason, Option<RunId>)> {
    let active = answer.producers.iter().find(|producer| !producer.ended);
    if let Some(active) = active {
        let reason = if answer.producers.iter().any(|producer| producer.ended) {
            CleanupReason::ConflictingProvenance
        } else {
            CleanupReason::SourceRunActive
        };
        return Err((reason, Some(active.run_id)));
    }
    if let Some(kept) = answer.producers.iter().find(|producer| producer.archived) {
        return Ok(kept.run_id);
    }
    match answer.producers.first() {
        Some(producer) => Err((CleanupReason::ArchiveUnavailable, Some(producer.run_id))),
        None if answer.other_content => Err((CleanupReason::ContentChanged, None)),
        None => Err((CleanupReason::NoProvenance, None)),
    }
}

pub(super) fn unclear(
    path: &str,
    reason: CleanupReason,
    fingerprint: Option<BlobHash>,
) -> CleanupEntry {
    CleanupEntry {
        path: safe(path),
        category: CleanupCategory::Unclear,
        source_run: None,
        reason,
        fingerprint,
    }
}
