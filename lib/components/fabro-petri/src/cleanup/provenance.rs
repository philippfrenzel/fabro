//! Which runs of the same project wrote a file with this content.
//!
//! The server answers from every run's `planning.output` records; a run's
//! worker asks it over the API with its own token. The server takes the
//! project from the asking run's stored spec, never from the request.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use async_trait::async_trait;
use chrono::Utc;
use fabro_client::Client;
use fabro_store::platform_records::PlanningOutputRecord;
use fabro_store::{
    ArtifactStore, PlatformRecord, PlatformRecordKind, RunSummaryStore,
};
use fabro_types::{
    BlobHash, PlanningFile, PlanningFileProvenance, PlanningProducer, PlanningProvenanceRequest,
    RunId, RunTarget,
};
use tokio::fs;

/// Why provenance could not be looked up.
#[derive(Debug, thiserror::Error)]
pub enum ProvenanceError {
    #[error("the run records could not be read")]
    Store(#[from] fabro_store::Error),
    #[error("the provenance request to the server failed")]
    Api(#[source] anyhow::Error),
}

/// Who wrote each file, one answer per asked file in order. The asking run is
/// never among the producers.
#[async_trait]
pub trait Provenance: Send + Sync {
    async fn lookup(
        &self,
        run_id: &RunId,
        files: &[PlanningFile],
    ) -> Result<Vec<PlanningFileProvenance>, ProvenanceError>;
}

/// What the answer is drawn from.
#[async_trait]
pub trait ProvenanceIndex: Send + Sync {
    /// Every run's registered outputs at any of `paths`.
    async fn outputs(
        &self,
        paths: &[String],
    ) -> Result<Vec<(RunId, PlanningOutputRecord)>, ProvenanceError>;

    /// The run's project and whether it has ended; `None` for a run that is
    /// gone.
    async fn run(&self, run_id: &RunId) -> Result<Option<RunFacts>, ProvenanceError>;

    /// Whether artifact storage holds this version of the run's file.
    async fn archived(&self, run_id: &RunId, hash: &BlobHash) -> Result<bool, ProvenanceError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunFacts {
    pub project: Option<String>,
    pub ended:   bool,
}

/// The project a target names: its GitHub repository or its local folder. A
/// run with no target belongs to none.
pub async fn project_of(target: Option<&RunTarget>) -> Option<String> {
    match target? {
        RunTarget::Git(git) => Some(format!("github:{}", git.repo.to_ascii_lowercase())),
        RunTarget::Folder { path } => {
            let canonical = fs::canonicalize(path)
                .await
                .map_or_else(|_| path.clone(), |path| path.to_string_lossy().into_owned());
            Some(format!("folder:{canonical}"))
        }
        RunTarget::None {} => None,
    }
}

#[async_trait]
impl<T: ProvenanceIndex + ?Sized> Provenance for T {
    async fn lookup(
        &self,
        run_id: &RunId,
        files: &[PlanningFile],
    ) -> Result<Vec<PlanningFileProvenance>, ProvenanceError> {
        let project = self.run(run_id).await?.and_then(|facts| facts.project);
        let outputs = match &project {
            Some(_) => {
                let paths: Vec<String> = files.iter().map(|file| file.path.clone()).collect();
                self.outputs(&paths).await?
            }
            None => Vec::new(),
        };
        let mut facts: HashMap<RunId, Option<RunFacts>> = HashMap::new();
        let mut answers = Vec::with_capacity(files.len());
        for file in files {
            let mut answer = PlanningFileProvenance {
                path:          file.path.clone(),
                producers:     Vec::new(),
                other_content: false,
            };
            let mut seen = HashSet::new();
            for (producer, output) in &outputs {
                if producer == run_id || output.path != file.path {
                    continue;
                }
                if !facts.contains_key(producer) {
                    facts.insert(*producer, self.run(producer).await?);
                }
                let Some(Some(found)) = facts.get(producer) else {
                    continue;
                };
                if found.project != project {
                    continue;
                }
                if output.fingerprint != file.fingerprint {
                    answer.other_content = true;
                } else if seen.insert(*producer) {
                    answer.producers.push(PlanningProducer {
                        run_id:   *producer,
                        ended:    found.ended,
                        issue:    output.issue,
                        archived: self.archived(producer, &output.fingerprint).await?,
                    });
                }
            }
            answers.push(answer);
        }
        Ok(answers)
    }
}

/// The server's own tables and artifact storage.
pub struct StoreProvenance {
    summaries: Arc<RunSummaryStore>,
    artifacts: ArtifactStore,
}

impl StoreProvenance {
    #[must_use]
    pub fn new(summaries: Arc<RunSummaryStore>, artifacts: ArtifactStore) -> Self {
        Self {
            summaries,
            artifacts,
        }
    }
}

#[async_trait]
impl ProvenanceIndex for StoreProvenance {
    async fn outputs(
        &self,
        paths: &[String],
    ) -> Result<Vec<(RunId, PlanningOutputRecord)>, ProvenanceError> {
        Ok(self
            .summaries
            .platform_records()
            .planning_outputs(paths)
            .await?)
    }

    async fn run(&self, run_id: &RunId) -> Result<Option<RunFacts>, ProvenanceError> {
        let Some(run) = self.summaries.get(run_id, Utc::now()).await? else {
            return Ok(None);
        };
        let created = self
            .summaries
            .platform_records()
            .read_kind(run_id, PlatformRecordKind::RunCreated)
            .await?;
        let target = created.iter().find_map(|stored| match &stored.record {
            PlatformRecord::RunCreated(created) => created.spec.target.as_ref(),
            _ => None,
        });
        Ok(Some(RunFacts {
            project: project_of(target).await,
            ended:   run.lifecycle.status.is_terminal(),
        }))
    }

    async fn archived(&self, run_id: &RunId, hash: &BlobHash) -> Result<bool, ProvenanceError> {
        let content = self.artifacts.get_capture(run_id, hash).await?;
        Ok(content.is_some_and(|content| BlobHash::new(&content) == *hash))
    }
}

/// The lookup as a run's worker reaches it.
pub struct HttpProvenance {
    client: Client,
}

impl HttpProvenance {
    #[must_use]
    pub fn new(client: Client) -> Self {
        Self { client }
    }
}

#[async_trait]
impl Provenance for HttpProvenance {
    async fn lookup(
        &self,
        run_id: &RunId,
        files: &[PlanningFile],
    ) -> Result<Vec<PlanningFileProvenance>, ProvenanceError> {
        let body = PlanningProvenanceRequest {
            files: files.to_vec(),
        };
        self.client
            .lookup_petri_planning_provenance(run_id, body)
            .await
            .map(|response| response.files)
            .map_err(ProvenanceError::Api)
    }
}
