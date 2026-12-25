//! Which runs of a project produced a temporary output: what a run's worker
//! asks the server before it treats a file in its workspace as stale.

use serde::{Deserialize, Serialize};

use crate::{BlobHash, RunId};

/// One file of a workspace, by its relative path and content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanningFile {
    pub path:        String,
    pub fingerprint: BlobHash,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanningProvenanceRequest {
    pub files: Vec<PlanningFile>,
}

/// A run of the same project that registered the file with this content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanningProducer {
    pub run_id:   RunId,
    /// Whether the run reached a terminal status.
    pub ended:    bool,
    /// The issue the file named, when it named one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue:    Option<u64>,
    /// Whether artifact storage still holds that version.
    pub archived: bool,
}

/// What is known about one asked file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanningFileProvenance {
    pub path:          String,
    pub producers:     Vec<PlanningProducer>,
    /// Whether a run of the project registered other content at this path.
    pub other_content: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanningProvenanceResponse {
    pub files: Vec<PlanningFileProvenance>,
}
