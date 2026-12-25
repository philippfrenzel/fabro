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
use fabro_store::{ArtifactStore, PlatformRecord, PlatformRecordKind, RunSummaryStore};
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

#[cfg(test)]
mod tests {
    use fabro_store::platform_records::{RunCreatedRecord, RunLifecycleKind, RunLifecycleRecord};
    use fabro_store::test_support;
    use fabro_types::{FailureReason, RunStatus, SuccessReason, test_support as types_support};
    use object_store::memory::InMemory;

    use super::*;
    use crate::projector::Projector;

    const PATH: &str = "tasks/plan.md";
    const PLAN: &[u8] = b"old plan\n";

    /// Every ended status frees a run's outputs, a crash (`dead`) and a
    /// failure like a success; a run that may still go on does not.
    #[tokio::test]
    async fn a_producer_has_ended_when_it_succeeded_failed_or_died() {
        let running = [
            (RunLifecycleKind::Runnable, RunStatus::Runnable),
            (RunLifecycleKind::Starting, RunStatus::Starting),
            (RunLifecycleKind::Running, RunStatus::Running),
        ];
        let failed = RunStatus::Failed {
            reason: FailureReason::WorkflowError,
        };
        let succeeded = RunStatus::Succeeded {
            reason: SuccessReason::Completed,
        };
        let paused = RunStatus::Paused { prior_block: None };
        for (last, ended) in [
            (None, false),
            (Some((RunLifecycleKind::Paused, paused)), false),
            (Some((RunLifecycleKind::Succeeded, succeeded)), true),
            (Some((RunLifecycleKind::Failed, failed)), true),
            (Some((RunLifecycleKind::Dead, RunStatus::Dead)), true),
        ] {
            let fixture = Fixture::new();
            let asking = fixture.run(&[]).await;
            let producer = fixture
                .run(&running.into_iter().chain(last).collect::<Vec<_>>())
                .await;
            let status = last.map_or(RunStatus::Running, |(_, status)| status);
            let stored = fixture
                .provenance
                .summaries
                .get(&producer, Utc::now())
                .await
                .expect("the row reads")
                .expect("the run is projected");
            assert_eq!(stored.lifecycle.status, status);
            fixture.write_plan(producer).await;

            let answers = fixture
                .provenance
                .lookup(&asking, &[PlanningFile {
                    path:        PATH.to_string(),
                    fingerprint: BlobHash::new(PLAN),
                }])
                .await
                .expect("the lookup answers");

            assert_eq!(
                answers[0].producers,
                vec![PlanningProducer {
                    run_id: producer,
                    ended,
                    issue: None,
                    archived: true,
                }],
                "{status}"
            );
        }
    }

    /// The server's stores over one in-memory database.
    struct Fixture {
        projector:  Arc<Projector>,
        provenance: StoreProvenance,
    }

    impl Fixture {
        fn new() -> Self {
            let pool = test_support::in_memory_pool_with(&[
                fabro_db::BLOBS_MIGRATION_SQL,
                fabro_db::RUNS_MIGRATION_SQL,
                fabro_db::DROP_RUN_EVENTS_MIGRATION_SQL,
                fabro_db::PETRI_RECORDS_MIGRATION_SQL,
                fabro_db::PETRI_PROJECTION_MIGRATION_SQL,
            ]);
            Self {
                projector:  Projector::new(pool.clone(), pool.clone()),
                provenance: StoreProvenance::new(
                    Arc::new(RunSummaryStore::new(pool)),
                    ArtifactStore::new(Arc::new(InMemory::new()), "provenance-test"),
                ),
            }
        }

        async fn append(&self, run_id: RunId, record: &PlatformRecord) {
            self.provenance
                .summaries
                .platform_records()
                .append(&run_id, record, None)
                .await
                .expect("the record stores");
        }

        /// A projected run of the one project that went through `transitions`.
        async fn run(&self, transitions: &[(RunLifecycleKind, RunStatus)]) -> RunId {
            let run_id = RunId::new();
            let mut spec = types_support::test_run_spec();
            spec.run_id = run_id;
            spec.target = Some(RunTarget::Folder {
                path: "/project".to_string(),
            });
            self.append(
                run_id,
                &PlatformRecord::RunCreated(RunCreatedRecord {
                    spec,
                    title: None,
                    parent_id: None,
                    retried_from: None,
                    web_url: None,
                }),
            )
            .await;
            for (kind, status) in transitions {
                let record = RunLifecycleRecord::new(*kind).with_status(*status);
                self.append(run_id, &PlatformRecord::RunLifecycle(record))
                    .await;
            }
            self.projector
                .project_run(run_id)
                .await
                .expect("the run projects");
            run_id
        }

        async fn write_plan(&self, run_id: RunId) {
            let fingerprint = BlobHash::new(PLAN);
            self.provenance
                .artifacts
                .put_capture(&run_id, &fingerprint, PLAN.to_vec().into())
                .await
                .expect("the content is kept");
            self.append(
                run_id,
                &PlatformRecord::PlanningOutput(PlanningOutputRecord {
                    execution: 0,
                    firing: 1,
                    attempt: 1,
                    path: PATH.to_string(),
                    fingerprint,
                    bytes: 9,
                    purpose: "plan".to_string(),
                    issue: None,
                }),
            )
            .await;
        }
    }
}
