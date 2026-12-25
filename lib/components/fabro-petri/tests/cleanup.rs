//! The mandatory workspace cleanup, over whole runs through `engine::run`
//! with the memory store and in-memory platform records, on the host and
//! through the scope's environment.

#![expect(
    clippy::disallowed_methods,
    reason = "the tests build repositories and read their history with git"
)]

use std::collections::BTreeMap;
use std::env;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use bytes::Bytes;
use fabro_petri::admission::AdmittedGraphs;
use fabro_petri::artifacts::{ArtifactWriteError, ArtifactWriter, StoreArtifactWriter};
use fabro_petri::blobs::Blobs;
use fabro_petri::check::{self, Bundle, CheckRequest, Launch};
use fabro_petri::checkpoint::{RunGitSettings, Site};
use fabro_petri::cleanup::provenance::Provenance;
use fabro_petri::controls::RunControls;
use fabro_petri::engine::{self, Execution, RunRequest, RunStatus};
use fabro_petri::fork::{self, ForkRequest};
use fabro_petri::hooks::{HooksSpec, Publication, RunPublisher};
use fabro_petri::platform_records::{PlatformRecordError, PlatformRecords};
use fabro_petri::providers::SandboxProviderConfig;
use fabro_petri::prune::{self, PruneRequest};
use fabro_petri::runtime::RuntimeSpec;
use fabro_petri::source::{RunSource, SourceRevision};
use fabro_petri::test_support::{MemoryBlobs, MemoryPlatformRecords, MemoryProvenance};
use fabro_store::platform_records::{
    CleanupCategory, CleanupEntry, CleanupOutcome, CleanupReason, PlanningOutputRecord,
    WorkspaceCleanupRecord,
};
use fabro_store::{
    ArtifactStore, PlatformRecord, PlatformRecordKind, StagePosition, StoredPlatformRecord,
};
use fabro_types::settings::run::{
    EnvironmentNetworkSettings, EnvironmentResourcesSettings, RunNamespace,
};
use fabro_types::{BlobHash, RunId, SandboxProviderKind};
use object_store::memory::InMemory;
use petri_store::{
    Access, Digest, LogId, MemoryRunStore, Record, RunKey, RunLogs, RunStore, StoreError,
};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

mod support;

const SETTINGS: &str = "_version = 1\n\n[workflow]\ngraph = \"workflow.fabro\"\n";

/// A command-only graph with no cleanup node.
fn workflow(stages: &str, edges: &str) -> String {
    format!(
        "digraph Cleanup {{\n  graph [goal=\"Check the cleanup\", default_max_retries=0]\n  start \
         [shape=Mdiamond]\n  exit [shape=Msquare]\n{stages}\n{edges}\n}}\n"
    )
}

/// A child that works only if it sees its parent's plan and no old TODO list.
const CHILD: &str = "digraph Child {\n  graph [goal=\"Read the plan\", default_max_retries=0]\n  start \
                     [shape=Mdiamond]\n  exit [shape=Msquare]\n  read [shape=parallelogram, \
                     goal_gate=true, script=\"test -e tasks/plan.md && test ! -e tasks/todo.md\"]\n  \
                     start -> read -> exit\n}\n";

/// One node that leaves a marker, so a test sees whether any node worked.
fn marker_workflow() -> String {
    workflow(
        "  work [shape=parallelogram, script=\"echo ran > marker.txt\"]\n  fix \
         [shape=parallelogram, script=\"echo fix > fix.txt\"]",
        "  start -> work -> exit\n  work -> fix [condition=\"outcome=failed\"]\n  fix -> exit",
    )
}

/// The `[run.artifacts] temporary` paths of `settings`.
fn temporary_of(settings: &str) -> Vec<String> {
    settings
        .split_once("temporary = [\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(path, _)| vec![path.to_string()])
        .unwrap_or_default()
}

fn admit(workflow: &str, settings: &str, repository: Option<PathBuf>) -> AdmittedGraphs {
    let admitted = check::check(&CheckRequest {
        bundle:             Bundle {
            files:        BTreeMap::from([
                ("workflow.fabro".to_string(), workflow.to_string()),
                ("workflow.toml".to_string(), settings.to_string()),
                ("child/workflow.fabro".to_string(), CHILD.to_string()),
                ("child/workflow.toml".to_string(), settings.to_string()),
            ]),
            entrypoint:   "workflow.fabro".to_string(),
            project_toml: None,
        },
        inputs:             BTreeMap::new(),
        vars:               BTreeMap::new(),
        launch:             Launch {
            repository,
            ..Launch::default()
        },
        runtime:            RuntimeSpec::default(),
        unbound_is_warning: false,
    })
    .expect("the bundle is admitted");
    AdmittedGraphs {
        graph:    admitted.graph,
        children: admitted.children,
    }
}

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

/// A bare repository whose `main` holds `files`.
async fn upstream(root: &Path, files: &[(&str, &str)]) -> PathBuf {
    let work = root.join("upstream-work");
    let bare = root.join("upstream.git");
    std::fs::create_dir_all(&work).expect("the work tree");
    git(&work, &["init", "-q", "-b", "main"]).await;
    for (path, content) in files {
        let path = work.join(path);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("the directory");
        std::fs::write(path, content).expect("the file");
    }
    git(&work, &["add", "-A"]).await;
    git(&work, &["commit", "-q", "--allow-empty", "-m", "initial"]).await;
    git(root, &[
        "clone",
        "-q",
        "--bare",
        &work.to_string_lossy(),
        &bare.to_string_lossy(),
    ])
    .await;
    bare
}

fn source(origin: &Path) -> RunSource {
    RunSource {
        origin:      format!("file://{}", origin.display()),
        revision:    SourceRevision::Branch("main".to_string()),
        branch:      "main".to_string(),
        depth:       None,
        credentials: None,
    }
}

#[derive(Default)]
struct RecordingPublisher {
    pushed: Mutex<Vec<String>>,
    /// Where a push really goes, for a test that forks from it.
    origin: Option<PathBuf>,
}

#[async_trait::async_trait]
impl RunPublisher for RecordingPublisher {
    async fn push(&self, site: &Site, branch: &str, sha: &str) -> Result<(), String> {
        if let (Some(origin), Site::Host(path)) = (&self.origin, site) {
            let refspec = format!("{sha}:refs/heads/{branch}");
            git(path, &[
                "push",
                "-q",
                "-f",
                &origin.to_string_lossy(),
                &refspec,
            ])
            .await;
        }
        self.pushed.lock().expect("locks").push(sha.to_string());
        Ok(())
    }

    async fn publish(&self, publication: &Publication) -> Result<(), String> {
        self.pushed
            .lock()
            .expect("locks")
            .push(publication.head_sha.clone());
        Ok(())
    }
}

/// Refuses the cleanup record.
struct RejectCleanup(Arc<MemoryPlatformRecords>);

#[async_trait::async_trait]
impl PlatformRecords for RejectCleanup {
    async fn append(
        &self,
        run_id: &RunId,
        record: &PlatformRecord,
        position: Option<StagePosition>,
    ) -> Result<StoredPlatformRecord, PlatformRecordError> {
        if record.kind() == PlatformRecordKind::WorkspaceCleanup {
            return Err(PlatformRecordError::Api(anyhow::anyhow!("unavailable")));
        }
        self.0.append(run_id, record, position).await
    }

    async fn read_kind(
        &self,
        run_id: &RunId,
        kind: PlatformRecordKind,
    ) -> Result<Vec<StoredPlatformRecord>, PlatformRecordError> {
        self.0.read_kind(run_id, kind).await
    }
}

/// Refuses captured content.
struct RejectContent;

#[async_trait::async_trait]
impl ArtifactWriter for RejectContent {
    async fn write(
        &self,
        _run_id: &RunId,
        _digest: &BlobHash,
        _bytes: Bytes,
    ) -> Result<(), ArtifactWriteError> {
        Err(ArtifactWriteError::Upload(anyhow::anyhow!("unavailable")))
    }
}

/// The in-memory store, refusing one append while the `crash` file exists.
struct CrashStore {
    inner: Arc<MemoryRunStore>,
    crash: PathBuf,
}

struct CrashLogs {
    inner: Arc<dyn RunLogs>,
    crash: PathBuf,
}

#[async_trait::async_trait]
impl RunStore for CrashStore {
    async fn open(&self, key: &RunKey, access: Access) -> Result<Arc<dyn RunLogs>, StoreError> {
        Ok(Arc::new(CrashLogs {
            inner: self.inner.open(key, access).await?,
            crash: self.crash.clone(),
        }))
    }
}

#[async_trait::async_trait]
impl RunLogs for CrashLogs {
    fn locator(&self) -> String {
        self.inner.locator()
    }

    async fn append(&self, log: &LogId, records: &[Record]) -> Result<(), StoreError> {
        if std::fs::remove_file(&self.crash).is_ok() {
            return Err(StoreError::backend(self.locator(), "append", "crashed"));
        }
        self.inner.append(log, records).await
    }

    async fn read(&self, log: &LogId) -> Result<Vec<Record>, StoreError> {
        self.inner.read(log).await
    }

    async fn put_blob(&self, bytes: &[u8]) -> Result<Digest, StoreError> {
        self.inner.put_blob(bytes).await
    }

    async fn get_blob(&self, digest: Digest) -> Result<Option<Vec<u8>>, StoreError> {
        self.inner.get_blob(digest).await
    }
}

struct Harness {
    run_id:         RunId,
    root:           tempfile::TempDir,
    store:          Arc<MemoryRunStore>,
    records:        Arc<MemoryPlatformRecords>,
    publisher:      Arc<RecordingPublisher>,
    source:         Option<RunSource>,
    /// The local folder the run targets.
    folder:         Option<PathBuf>,
    sandboxed:      bool,
    provider:       SandboxProviderKind,
    reject:         bool,
    reject_content: bool,
    artifacts:      ArtifactStore,
    provenance:     Option<Arc<MemoryProvenance>>,
    /// Whether the next lifetime resumes the recorded run.
    resumed:        bool,
}

impl Harness {
    fn new(sandboxed: bool) -> Self {
        Self {
            run_id: RunId::new(),
            root: tempfile::tempdir().expect("a temp dir"),
            store: Arc::new(MemoryRunStore::new()),
            records: Arc::new(MemoryPlatformRecords::new()),
            publisher: Arc::default(),
            source: None,
            folder: None,
            sandboxed,
            provider: SandboxProviderKind::LOCAL,
            reject: false,
            reject_content: false,
            artifacts: ArtifactStore::new(Arc::new(InMemory::new()), "cleanup-test"),
            provenance: None,
            resumed: false,
        }
    }

    async fn with_upstream(sandboxed: bool, files: &[(&str, &str)]) -> Self {
        let mut harness = Self::new(sandboxed);
        let origin = upstream(harness.root.path(), files).await;
        harness.source = Some(source(&origin));
        harness
    }

    fn workspace(&self) -> PathBuf {
        self.root
            .path()
            .join("run/scopes/invocation-0-scope-0/work")
    }

    fn read(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(self.workspace().join(path)).ok()
    }

    async fn run(&self, workflow: &str, settings: &str) -> engine::RunOutcome {
        let store = Arc::clone(&self.store) as Arc<dyn petri_store::RunStore>;
        self.try_run(workflow, settings, store)
            .await
            .expect("the run executes")
    }

    /// [`run`](Self::run) in a container, which is removed afterwards.
    async fn run_and_prune(&self, workflow: &str, settings: &str) -> engine::RunOutcome {
        let store = Arc::clone(&self.store) as Arc<dyn petri_store::RunStore>;
        let outcome = self.try_run(workflow, settings, Arc::clone(&store)).await;
        prune::prune(PruneRequest {
            sandbox: SandboxProviderConfig::from_lookup(None, |name| env::var(name).ok()),
            run_id: self.run_id.to_string(),
            run_dir: self.root.path().join("run"),
            store,
            provider: self.provider.clone(),
        })
        .await
        .expect("the test container is pruned");
        outcome.expect("the run executes")
    }

    async fn try_run(
        &self,
        workflow: &str,
        settings: &str,
        store: Arc<dyn petri_store::RunStore>,
    ) -> Result<engine::RunOutcome, engine::RunError> {
        let graphs = admit(workflow, settings, self.folder.clone());
        let interviewer = support::no_questions(Arc::new(support::Silent));
        let records: Arc<dyn PlatformRecords> = if self.reject {
            Arc::new(RejectCleanup(Arc::clone(&self.records)))
        } else {
            self.records.clone()
        };
        let hooks = HooksSpec {
            records,
            git: RunGitSettings {
                host_workspaces: !self.sandboxed,
                ..RunGitSettings::default()
            },
            artifacts: Vec::new(),
            temporary: temporary_of(settings),
            test_gates: None,
            artifact_writer: if self.reject_content {
                Arc::new(RejectContent)
            } else {
                Arc::new(StoreArtifactWriter::new(self.artifacts.clone()))
            },
            source: self.source.clone(),
            folder: self.folder.clone(),
            provenance: self
                .provenance
                .clone()
                .map(|provenance| provenance as Arc<dyn Provenance>),
            // A run with no repository has nothing to publish.
            publisher: self
                .source
                .as_ref()
                .map(|_| Arc::clone(&self.publisher) as Arc<dyn RunPublisher>),
        };
        engine::run(RunRequest {
            run_id: self.run_id.to_string(),
            run_dir: self.root.path().join("run"),
            execution: if self.resumed {
                Execution::Resume(graphs)
            } else {
                Execution::Start(graphs)
            },
            store,
            runtime: RuntimeSpec {
                sandbox: SandboxProviderConfig::from_lookup(None, |name| env::var(name).ok()),
                ..RuntimeSpec::default()
            },
            provider: self.provider.clone(),
            resources: EnvironmentResourcesSettings::default(),
            network: EnvironmentNetworkSettings::default(),
            cancel: CancellationToken::new(),
            controls: RunControls::new(),
            observers: vec![interviewer.observer()],
            interviewer: Arc::new(interviewer),
            secrets: None,
            blobs: Some(Arc::new(MemoryBlobs::new()) as Arc<dyn Blobs>),
            hooks: Some(hooks),
        })
        .await
    }

    /// Run until a node creates `crash`, when the store refuses its next
    /// write: the lifetime ends as a killed worker's does.
    async fn interrupt(&self, workflow: &str) {
        let store = Arc::new(CrashStore {
            inner: Arc::clone(&self.store),
            crash: self.root.path().join("crash"),
        });
        let first = self.try_run(workflow, SETTINGS, store).await;
        assert!(
            matches!(first, Err(engine::RunError::StoreFailed(_))),
            "{first:?}"
        );
    }

    /// The shell command that interrupts the run, the first time only.
    fn crash_once(&self) -> String {
        let root = self.root.path().display();
        format!("test -e {root}/crashed || touch {root}/crash {root}/crashed")
    }

    fn decisions(&self) -> Vec<WorkspaceCleanupRecord> {
        self.records
            .records(&self.run_id)
            .into_iter()
            .filter_map(|stored| match stored.record {
                PlatformRecord::WorkspaceCleanup(record) => Some(record),
                _ => None,
            })
            .collect()
    }

    fn outputs(&self) -> Vec<PlanningOutputRecord> {
        self.records
            .records(&self.run_id)
            .into_iter()
            .filter_map(|stored| match stored.record {
                PlatformRecord::PlanningOutput(record) => Some(record),
                _ => None,
            })
            .collect()
    }

    fn kinds(&self) -> Vec<PlatformRecordKind> {
        self.records
            .records(&self.run_id)
            .iter()
            .map(|stored| stored.record.kind())
            .collect()
    }
}

/// The record comes before anything a node leaves behind, for an empty
/// target and a repository with nothing to decide, on both sites.
#[tokio::test]
async fn a_custom_graph_shows_the_decision_before_its_first_node() {
    for sandboxed in [false, true] {
        for harness in [
            Harness::new(sandboxed),
            Harness::with_upstream(sandboxed, &[("tasks/notes.md", "keep")]).await,
        ] {
            let outcome = harness.run(&marker_workflow(), SETTINGS).await;

            assert_eq!(outcome.status, RunStatus::Success, "{outcome:?}");
            let decisions = harness.decisions();
            assert_eq!(decisions.len(), 1, "{decisions:?}");
            assert_eq!(decisions[0].outcome, CleanupOutcome::Cleared);
            assert_eq!(decisions[0].entries, Vec::new());
            assert_eq!(
                harness.kinds().first(),
                Some(&PlatformRecordKind::WorkspaceCleanup),
                "sandboxed={sandboxed}"
            );
        }
    }
}

/// A known path nobody is known to have produced blocks: no node, no commit,
/// no push, the file as it was, whatever the graph's failure edges say.
#[tokio::test]
async fn a_known_path_without_provenance_blocks_the_run() {
    for sandboxed in [false, true] {
        let harness = Harness::with_upstream(sandboxed, &[("tasks/plan.md", "old plan\n")]).await;

        let outcome = harness.run(&marker_workflow(), SETTINGS).await;

        assert_eq!(outcome.status, RunStatus::Failed, "{outcome:?}");
        let failure = outcome.failure.expect("a reason");
        assert!(failure.contains("tasks/plan.md"), "{failure}");
        assert_eq!(harness.read("marker.txt"), None, "sandboxed={sandboxed}");
        assert_eq!(harness.read("fix.txt"), None);
        assert_eq!(harness.read("tasks/plan.md").as_deref(), Some("old plan\n"));
        assert_eq!(
            git(&harness.workspace(), &["rev-list", "--count", "HEAD"]).await,
            "1",
            "no commit was added"
        );
        assert_eq!(
            git(&harness.workspace(), &["status", "--porcelain"]).await,
            ""
        );
        assert!(harness.publisher.pushed.lock().expect("locks").is_empty());
        let decisions = harness.decisions();
        assert_eq!(decisions[0].outcome, CleanupOutcome::Blocked);
        assert_eq!(decisions[0].entries[0].category, CleanupCategory::Unclear);
        assert_eq!(decisions[0].entries[0].reason, CleanupReason::NoProvenance);
        assert!(!harness.kinds().contains(&PlatformRecordKind::Checkpoint));
    }
}

/// A run of the local folder `name` under the harness, a repository holding
/// `files` in one commit.
async fn folder_harness(files: &[(&str, &str)]) -> (Harness, PathBuf) {
    let mut harness = Harness::new(false);
    let folder = harness.root.path().join("folder");
    for (path, content) in files {
        let path = folder.join(path);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("the directory");
        std::fs::write(path, content).expect("the file");
    }
    git(&folder, &["init", "-q", "-b", "main"]).await;
    git(&folder, &["add", "-A"]).await;
    git(&folder, &["commit", "-q", "--allow-empty", "-m", "initial"]).await;
    harness.folder = Some(folder.clone());
    (harness, folder)
}

/// The folder is cloned by the `start` stage, so the decision follows the
/// clone: an old plan in the repository blocks before the first work node.
#[tokio::test]
async fn a_folder_with_an_old_plan_blocks_before_the_first_work_node() {
    let (harness, folder) = folder_harness(&[("tasks/plan.md", "old plan\n")]).await;

    let outcome = harness.run(&marker_workflow(), SETTINGS).await;

    assert_eq!(outcome.status, RunStatus::Failed, "{outcome:?}");
    assert_eq!(harness.read("marker.txt"), None);
    assert_eq!(harness.read("tasks/plan.md").as_deref(), Some("old plan\n"));
    assert_eq!(git(&folder, &["rev-list", "--count", "HEAD"]).await, "1");
    let decisions = harness.decisions();
    assert_eq!(decisions.len(), 1, "{decisions:?}");
    assert_eq!(decisions[0].entries[0].path, "tasks/plan.md");
    assert!(!harness.kinds().contains(&PlatformRecordKind::Checkpoint));
}

#[tokio::test]
async fn a_folder_with_uncommitted_changes_blocks_and_stays_as_it_is() {
    let (harness, folder) = folder_harness(&[("code.rs", "one\n")]).await;
    std::fs::write(folder.join("code.rs"), "two\n").expect("a change");
    let index = std::fs::read(folder.join(".git/index")).expect("the index");

    let outcome = harness.run(&marker_workflow(), SETTINGS).await;

    assert_eq!(outcome.status, RunStatus::Failed, "{outcome:?}");
    assert_eq!(harness.read("marker.txt"), None);
    assert_eq!(
        std::fs::read(folder.join(".git/index")).expect("the index"),
        index
    );
    assert_eq!(
        std::fs::read_to_string(folder.join("code.rs")).expect("the file"),
        "two\n"
    );
    let decisions = harness.decisions();
    assert_eq!(
        decisions[0].entries[0].reason,
        CleanupReason::UncommittedChanges
    );
}

#[tokio::test]
async fn a_folder_that_is_clean_or_no_repository_starts() {
    let (clean, _) = folder_harness(&[("code.rs", "one\n")]).await;
    let mut plain = Harness::new(false);
    let folder = plain.root.path().join("plain");
    std::fs::create_dir_all(&folder).expect("the folder");
    std::fs::write(folder.join("notes.txt"), "x").expect("a file");
    plain.folder = Some(folder);

    for harness in [clean, plain] {
        let outcome = harness.run(&marker_workflow(), SETTINGS).await;

        assert_eq!(outcome.status, RunStatus::Success, "{outcome:?}");
        assert_eq!(harness.read("marker.txt").as_deref(), Some("ran\n"));
        assert_eq!(harness.decisions()[0].outcome, CleanupOutcome::Cleared);
        let records = harness.records.records(&harness.run_id);
        assert_eq!(
            records[0].record.kind(),
            PlatformRecordKind::WorkspaceCleanup
        );
        // The clocks of the server and the worker may tie or invert: the
        // position puts the decision after `start` and before its routes.
        let branch = records
            .iter()
            .find(|stored| stored.record.kind() == PlatformRecordKind::RunBranch)
            .expect("the branch record, which start's checkpoint wrote");
        assert!(branch.position.is_some());
        assert_eq!(records[0].position, branch.position);
    }
}

#[tokio::test]
async fn no_node_starts_when_the_decision_cannot_be_stored() {
    let mut harness = Harness::new(false);
    harness.reject = true;

    let outcome = harness.run(&marker_workflow(), SETTINGS).await;

    assert_eq!(outcome.status, RunStatus::Failed, "{outcome:?}");
    assert_eq!(harness.read("marker.txt"), None);
    assert!(harness.publisher.pushed.lock().expect("locks").is_empty());
}

/// Every new version of a handover file is kept with its content; an
/// unchanged one is not recorded twice, and a failing run's files count too.
#[tokio::test]
async fn register_every_new_version_of_a_temporary_output() {
    let workflow = workflow(
        "  plan [shape=parallelogram, script=\"mkdir -p tasks && printf 'Source issue: #7\\\\n' > \
         tasks/plan.md\"]\n  same [shape=parallelogram, script=\"echo other > notes.txt\"]\n  \
         last [shape=parallelogram, script=\"echo two > tasks/plan.md; exit 1\"]",
        "  start -> plan -> same -> last -> exit",
    );
    for sandboxed in [false, true] {
        let harness = Harness::with_upstream(sandboxed, &[("code.rs", "x")]).await;

        harness.run(&workflow, SETTINGS).await;

        let outputs = harness.outputs();
        assert_eq!(outputs.len(), 2, "sandboxed={sandboxed}: {outputs:?}");
        assert_eq!(outputs[0].path, "tasks/plan.md");
        assert_eq!(outputs[0].purpose, "plan");
        assert_eq!(outputs[0].issue, Some(7));
        assert_eq!(outputs[1].fingerprint, BlobHash::new(b"two\n"));
        for output in outputs {
            let content = harness
                .artifacts
                .get_capture(&harness.run_id, &output.fingerprint)
                .await
                .expect("the store reads")
                .expect("the version is kept");
            assert_eq!(BlobHash::new(&content), output.fingerprint);
        }
    }
}

#[tokio::test]
async fn register_nothing_without_the_kept_content_and_let_the_node_go_on() {
    let mut harness = Harness::new(false);
    harness.reject_content = true;
    let workflow = workflow(
        "  plan [shape=parallelogram, script=\"mkdir -p tasks && echo p > tasks/plan.md\"]",
        "  start -> plan -> exit",
    );

    let outcome = harness.run(&workflow, SETTINGS).await;

    assert_eq!(outcome.status, RunStatus::Success, "{outcome:?}");
    assert_eq!(harness.outputs(), Vec::new());
}

const PLAN: &str = "# Old plan\n";
const TODO: &str = "- [x] old\n";

/// Files cleanup must leave byte for byte, some beside the handover files.
const KEPT: &[(&str, &str)] = &[
    ("tasks/adr/0001-keep.md", "adr\n"),
    ("tasks/notes.md", "notes\n"),
    ("SPEC.md", "spec\n"),
    ("CLAUDE.md", "instructions\n"),
    ("src/main.rs", "fn main() {}\n"),
];

/// Run A leaves a plan and a TODO list; the returned harness is run B of the
/// same project, over a repository that carries them, plus `extra`.
async fn after_a_run(sandboxed: bool, a_ended: bool, extra: &[(&str, &str)]) -> (Harness, RunId) {
    let mut a = Harness::new(sandboxed);
    a.run(
        &workflow(
            "  plan [shape=parallelogram, script=\"mkdir -p tasks && printf '# Old plan\\\\n' > \
             tasks/plan.md && printf -- '- [x] old\\\\n' > tasks/todo.md\"]",
            "  start -> plan -> exit",
        ),
        SETTINGS,
    )
    .await;
    assert_eq!(a.outputs().len(), 2, "{:?}", a.outputs());

    let mut files = vec![("tasks/plan.md", PLAN), ("tasks/todo.md", TODO)];
    files.retain(|(path, _)| !extra.iter().any(|(other, _)| other == path));
    files.extend_from_slice(KEPT);
    files.extend_from_slice(extra);
    let mut b = Harness::with_upstream(sandboxed, &files).await;
    b.records = Arc::clone(&a.records);
    b.artifacts = a.artifacts.clone();
    let provenance = Arc::new(MemoryProvenance::new(
        Arc::clone(&b.records),
        b.artifacts.clone(),
    ));
    provenance.set_run(a.run_id, "project", a_ended);
    provenance.set_run(b.run_id, "project", false);
    b.provenance = Some(provenance);
    a.source = None;
    (b, a.run_id)
}

/// B neither sees A's files nor deletes them from the project, and writes its
/// own at the same path.
#[tokio::test]
async fn stale_outputs_of_a_finished_run_are_hidden_without_a_deletion() {
    for sandboxed in [false, true] {
        let (b, a) = after_a_run(sandboxed, true, &[]).await;
        let workflow = workflow(
            "  work [shape=parallelogram, goal_gate=true, script=\"test ! -e tasks/plan.md && test ! \
             -e tasks/todo.md && test -z \\\"$(git status --porcelain)\\\" && mkdir -p tasks && \
             echo mine > tasks/plan.md\"]",
            "  start -> work -> exit",
        );

        let outcome = b.run(&workflow, SETTINGS).await;

        assert_eq!(
            outcome.status,
            RunStatus::Success,
            "sandboxed={sandboxed}: {outcome:?}"
        );
        let decision = &b.decisions()[0];
        assert_eq!(
            (decision.outcome, decision.removed, decision.unclear),
            (CleanupOutcome::Cleared, 2, 0),
            "{decision:?}"
        );
        assert!(
            decision
                .entries
                .iter()
                .all(|entry| entry.source_run == Some(a))
        );
        let workspace = b.workspace();
        let initial = git(&workspace, &["rev-list", "--max-parents=0", "HEAD"]).await;
        assert_eq!(
            git(&workspace, &["diff", "--name-status", &initial, "HEAD"]).await,
            "M\ttasks/plan.md",
            "the only change of the run is its own plan"
        );
        assert_eq!(
            git(&workspace, &["show", "HEAD:tasks/todo.md"]).await,
            TODO.trim()
        );
        for (path, content) in KEPT {
            assert_eq!(b.read(path).as_deref(), Some(*content), "{path}");
        }
    }
}

/// Settings that declare the one file of the public repository the Docker
/// tests check out.
const DECLARING_README: &str = "_version = 1\n\n[workflow]\ngraph = \"workflow.fabro\"\n\n[run.artifacts]\ntemporary = [\"README\"]\n";

/// Run A, then run B, each in its own container: B's container holds the
/// checkout with A's file, which B neither sees nor deletes.
#[tokio::test]
async fn stale_outputs_are_hidden_inside_a_docker_container() {
    if !fabro_test::docker_available() {
        return;
    }
    let mut a = Harness::new(true);
    a.provider = SandboxProviderKind::DOCKER;
    let outcome = a
        .run_and_prune(
            &workflow(
                "  note [shape=parallelogram, script=\"echo 'Hello World!' > README\"]",
                "  start -> note -> exit",
            ),
            DECLARING_README,
        )
        .await;
    assert_eq!(outcome.status, RunStatus::Success, "{outcome:?}");
    assert_eq!(a.outputs().len(), 1, "{:?}", a.outputs());

    let mut b = Harness::new(true);
    b.provider = SandboxProviderKind::DOCKER;
    b.source = Some(RunSource {
        origin:      "https://github.com/octocat/Hello-World.git".to_string(),
        revision:    SourceRevision::Branch("master".to_string()),
        branch:      "master".to_string(),
        depth:       Some(1),
        credentials: None,
    });
    b.records = Arc::clone(&a.records);
    b.artifacts = a.artifacts.clone();
    let provenance = Arc::new(MemoryProvenance::new(
        Arc::clone(&b.records),
        b.artifacts.clone(),
    ));
    provenance.set_run(a.run_id, "project", true);
    provenance.set_run(b.run_id, "project", false);
    b.provenance = Some(provenance);
    let outcome = b
        .run_and_prune(
            &workflow(
                "  look [shape=parallelogram, goal_gate=true, script=\"test ! -e README && test -z \
                 \\\"$(git status --porcelain)\\\" && git cat-file -e HEAD:README\"]\n  \
                 write [shape=parallelogram, goal_gate=true, script=\"echo mine > README\"]\n  \
                 check [shape=parallelogram, goal_gate=true, script=\"test \\\"$(cat README)\\\" \
                 = mine && test \\\"$(git show --format= --name-status HEAD | cut -c1)\\\" = M\"]",
                "  start -> look -> write -> check -> exit",
            ),
            DECLARING_README,
        )
        .await;

    assert_eq!(outcome.status, RunStatus::Success, "{outcome:?}");
    let decisions = b.decisions();
    assert_eq!(decisions.len(), 1, "{decisions:?}");
    assert_eq!(decisions[0].outcome, CleanupOutcome::Cleared);
    assert_eq!(decisions[0].removed, 1);
    assert_eq!(decisions[0].entries[0].path, "README");
    assert_eq!(decisions[0].entries[0].source_run, Some(a.run_id));
}

/// One candidate that cannot be proven stale keeps every file in place.
#[tokio::test]
async fn stale_files_stay_when_any_candidate_is_unclear() {
    type Case = (bool, &'static [(&'static str, &'static str)], CleanupReason);
    let cases: [Case; 3] = [
        (
            true,
            &[("tasks/plan.md", "edited by hand\n")],
            CleanupReason::ContentChanged,
        ),
        (
            true,
            &[("tasks/review.md", "whose?\n")],
            CleanupReason::NoProvenance,
        ),
        (false, &[], CleanupReason::SourceRunActive),
    ];
    for (a_ended, extra, reason) in cases {
        let (b, _) = after_a_run(false, a_ended, extra).await;

        let outcome = b.run(&marker_workflow(), SETTINGS).await;

        assert_eq!(outcome.status, RunStatus::Failed, "{reason}: {outcome:?}");
        assert_eq!(b.read("marker.txt"), None);
        assert_eq!(b.read("tasks/todo.md").as_deref(), Some(TODO), "{reason}");
        let decision = &b.decisions()[0];
        assert_eq!(decision.removed, 0, "{decision:?}");
        assert!(
            decision.entries.iter().any(|entry| entry.reason == reason),
            "{decision:?}"
        );
    }
}

/// A version artifact storage no longer holds is not hidden.
#[tokio::test]
async fn stale_files_without_their_saved_version_block() {
    let (b, a) = after_a_run(false, true, &[]).await;
    b.artifacts
        .delete_capture(&a, &BlobHash::new(PLAN.as_bytes()))
        .await
        .expect("the capture is deleted");

    let outcome = b.run(&marker_workflow(), SETTINGS).await;

    assert_eq!(outcome.status, RunStatus::Failed, "{outcome:?}");
    assert_eq!(b.read("tasks/plan.md").as_deref(), Some(PLAN));
    assert!(
        b.decisions()[0]
            .entries
            .iter()
            .any(|entry| entry.reason == CleanupReason::ArchiveUnavailable)
    );
}

/// A plan of the run's own, a crash, then a node that checks what it sees.
fn interrupted_workflow(crash: &str) -> String {
    workflow(
        &format!(
            "  plan [shape=parallelogram, script=\"mkdir -p tasks && echo mine > tasks/plan.md\"]\n  \
             stop [shape=parallelogram, script=\"{crash}\"]\n  work [shape=parallelogram, \
             goal_gate=true, script=\"test \\\"$(cat tasks/plan.md)\\\" = mine && test ! -e \
             tasks/todo.md\"]"
        ),
        "  start -> plan -> stop -> work -> exit",
    )
}

/// A resume keeps the decision and the run's own plan: it only hides the old
/// files again, and does not check anew.
#[tokio::test]
async fn a_resume_keeps_the_decision_and_the_runs_own_plan() {
    let (mut b, a) = after_a_run(false, true, &[]).await;
    let workflow = interrupted_workflow(&b.crash_once());
    b.interrupt(&workflow).await;

    // A check made now would block on the source run.
    b.provenance
        .as_ref()
        .expect("provenance")
        .set_run(a, "project", false);
    b.resumed = true;
    let outcome = b.run(&workflow, SETTINGS).await;

    assert_eq!(outcome.status, RunStatus::Success, "{outcome:?}");
    assert_eq!(b.decisions().len(), 1, "{:?}", b.decisions());
}

/// A run started before the update has checkpoints and no decision: it goes
/// on without a check.
#[tokio::test]
async fn a_run_from_before_the_update_resumes_without_a_check() {
    let mut harness = Harness::new(false);
    let workflow = interrupted_workflow(&harness.crash_once());
    harness.interrupt(&workflow).await;

    let before = MemoryPlatformRecords::new();
    for stored in harness.records.records(&harness.run_id) {
        if !matches!(
            stored.record,
            PlatformRecord::WorkspaceCleanup(_) | PlatformRecord::PlanningOutput(_)
        ) {
            before
                .append(&harness.run_id, &stored.record, stored.position)
                .await
                .expect("the record is copied");
        }
    }
    harness.records = Arc::new(before);
    harness.resumed = true;
    let outcome = harness.run(&workflow, SETTINGS).await;

    assert_eq!(outcome.status, RunStatus::Success, "{outcome:?}");
    assert_eq!(harness.decisions(), Vec::new());
    assert_eq!(harness.outputs(), Vec::new());
}

/// A fork keeps the planning of its checkpoint and what its source hid.
#[tokio::test]
async fn a_fork_keeps_its_checkpoints_planning_and_the_sources_decision() {
    let (mut b, a) = after_a_run(false, true, &[]).await;
    let origin = b.root.path().join("upstream.git");
    b.publisher = Arc::new(RecordingPublisher {
        origin: Some(origin),
        ..RecordingPublisher::default()
    });
    let workflow = workflow(
        "  plan [shape=parallelogram, script=\"mkdir -p tasks && echo mine > tasks/plan.md\"]\n  \
         work [shape=parallelogram, goal_gate=true, script=\"test \\\"$(cat tasks/plan.md)\\\" = mine \
         && test ! -e tasks/todo.md\"]",
        "  start -> plan -> work -> exit",
    );
    let outcome = b.run(&workflow, SETTINGS).await;
    assert_eq!(outcome.status, RunStatus::Success, "{outcome:?}");
    let checkpoint = b
        .records
        .records(&b.run_id)
        .into_iter()
        .filter(|stored| stored.record.kind() == PlatformRecordKind::Checkpoint)
        .nth(1)
        .and_then(|stored| stored.position)
        .expect("the plan's checkpoint");

    let mut forked = Harness::new(false);
    forked.store = Arc::clone(&b.store);
    forked.records = Arc::clone(&b.records);
    forked.artifacts = b.artifacts.clone();
    forked.source = b.source.clone();
    forked.publisher = Arc::clone(&b.publisher);
    forked.provenance = b.provenance.clone();
    fork::fork(ForkRequest {
        source:       b.run_id,
        fork:         forked.run_id,
        fork_run_dir: forked.root.path().join("run"),
        store:        Arc::clone(&forked.store) as Arc<dyn RunStore>,
        records:      forked.records.clone(),
        position:     fork::position(checkpoint.execution, checkpoint.firing),
        rerun_last:   false,
        settings:     RunNamespace::default(),
    })
    .await
    .expect("the fork is seeded");
    // A check made now would block on the source run.
    forked
        .provenance
        .as_ref()
        .expect("provenance")
        .set_run(a, "project", false);
    forked.resumed = true;

    let outcome = forked.run(&workflow, SETTINGS).await;

    assert_eq!(outcome.status, RunStatus::Success, "{outcome:?}");
    assert_eq!(forked.decisions(), b.decisions());
}

/// Parallel branches share a workspace: it is decided once.
#[tokio::test]
async fn a_shared_workspace_is_decided_once() {
    let (b, _) = after_a_run(false, true, &[]).await;
    let workflow = workflow(
        "  split [shape=component]\n  a [shape=parallelogram, script=\"test ! -e tasks/plan.md\"]\n  \
         b [shape=parallelogram, script=\"test ! -e tasks/todo.md\"]\n  merge [shape=tripleoctagon]",
        "  start -> split\n  split -> a\n  split -> b\n  a -> merge\n  b -> merge\n  merge -> exit",
    );

    let outcome = b.run(&workflow, SETTINGS).await;

    assert_eq!(outcome.status, RunStatus::Success, "{outcome:?}");
    assert_eq!(b.decisions().len(), 1, "{:?}", b.decisions());
}

/// A child run works in its parent's workspace: it is not decided again, so
/// the parent's own plan stays.
#[tokio::test]
async fn a_child_keeps_the_inherited_workspace_as_its_parent_left_it() {
    let (b, _) = after_a_run(false, true, &[]).await;
    let workflow = workflow(
        "  plan [shape=parallelogram, script=\"mkdir -p tasks && echo mine > tasks/plan.md\"]\n  child \
         [shape=house, stack.child_workflow=\"child/workflow.fabro\"]",
        "  start -> plan -> child -> exit",
    );

    let outcome = b.run(&workflow, SETTINGS).await;

    assert_eq!(outcome.status, RunStatus::Success, "{outcome:?}");
    assert_eq!(b.decisions().len(), 1, "{:?}", b.decisions());
}

const DECLARING: &str = "_version = 1\n\n[workflow]\ngraph = \"workflow.fabro\"\n\n[run.artifacts]\ntemporary = [\"notes/handover.md\"]\n";

/// A declared output is registered and, unchanged and after its run ended,
/// hidden like a known file; a declaration alone never removes anything.
#[tokio::test]
async fn a_declared_output_needs_provenance_like_a_known_one() {
    let a = Harness::new(false);
    a.run(
        &workflow(
            "  note [shape=parallelogram, script=\"mkdir -p notes && echo n > notes/handover.md\"]",
            "  start -> note -> exit",
        ),
        DECLARING,
    )
    .await;
    assert_eq!(
        a.outputs()[0].path,
        "notes/handover.md",
        "{:?}",
        a.outputs()
    );
    assert_eq!(a.outputs()[0].purpose, "declared");

    for (content, status) in [("n\n", RunStatus::Success), ("mine\n", RunStatus::Failed)] {
        let mut b = Harness::with_upstream(false, &[("notes/handover.md", content)]).await;
        b.records = Arc::clone(&a.records);
        b.artifacts = a.artifacts.clone();
        let provenance = Arc::new(MemoryProvenance::new(
            Arc::clone(&b.records),
            b.artifacts.clone(),
        ));
        provenance.set_run(a.run_id, "project", true);
        provenance.set_run(b.run_id, "project", false);
        b.provenance = Some(provenance);

        let outcome = b.run(&marker_workflow(), DECLARING).await;

        assert_eq!(outcome.status, status, "{outcome:?}");
        assert_eq!(
            b.read("notes/handover.md").is_none(),
            status == RunStatus::Success
        );
    }
}

/// A resume of a run that was blocked checks before any node works, also in
/// a folder run, whose first check waits for the clone.
#[tokio::test]
async fn a_resumed_blocked_folder_run_checks_before_the_next_node() {
    let (mut harness, _) = folder_harness(&[(".gitignore", "tasks/\n")]).await;
    let workflow = workflow(
        &format!(
            "  stop [shape=parallelogram, script=\"{}\"]\n  work [shape=parallelogram, \
             script=\"echo ran > marker.txt\"]",
            harness.crash_once()
        ),
        "  start -> stop -> work -> exit",
    );
    harness.interrupt(&workflow).await;
    harness
        .records
        .append(
            &harness.run_id,
            &PlatformRecord::WorkspaceCleanup(WorkspaceCleanupRecord::new(
                "invocation-0-scope-0".to_string(),
                vec![CleanupEntry {
                    path:        "tasks/plan.md".to_string(),
                    category:    CleanupCategory::Unclear,
                    source_run:  None,
                    reason:      CleanupReason::NoProvenance,
                    fingerprint: None,
                }],
            )),
            None,
        )
        .await
        .expect("the record is appended");
    std::fs::create_dir_all(harness.workspace().join("tasks")).expect("the directory");
    std::fs::write(harness.workspace().join("tasks/plan.md"), "old\n").expect("the plan");
    harness.resumed = true;

    let outcome = harness.run(&workflow, SETTINGS).await;

    assert_eq!(outcome.status, RunStatus::Failed, "{outcome:?}");
    assert_eq!(harness.read("marker.txt"), None);
}
