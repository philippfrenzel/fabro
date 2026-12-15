//! The workflow catalog: the workflows this server can offer, read from the
//! workflow directories on disk rather than from runs, so a workflow shows up
//! before it has ever run.
//!
//! Two roots are scanned, the same two `fabro run <name>` resolves names
//! against: the project's `.fabro/workflows/` (found from the server's
//! working directory) and the user's `~/.fabro/workflows/`. A workflow is a
//! directory holding a `workflow.toml`; its slug is the directory name. A
//! project workflow hides a user workflow with the same slug.
//!
//! Scanning is synchronous file I/O: async callers run it on the blocking
//! pool.
//!
//! Entries are read leniently: a `workflow.toml` that does not parse still
//! lists, under its slug, so one broken file never hides the rest.

use std::path::{Path, PathBuf};

use fabro_config::project::{self, WorkflowSource};

/// File name that marks a directory as a workflow.
const WORKFLOW_TOML: &str = "workflow.toml";
/// Graph file used when `workflow.toml` names none (see the config defaults).
const DEFAULT_GRAPH: &str = "workflow.fabro";

/// The directories a catalog scans, in precedence order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct WorkflowCatalog {
    roots: Vec<CatalogRoot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct CatalogRoot {
    /// The directory whose subdirectories are workflows.
    workflows_dir: PathBuf,
    source:        WorkflowSource,
    /// Directory that displayed file names are relative to, when the root
    /// belongs to a project; user workflows display absolute paths.
    display_base:  Option<PathBuf>,
}

/// One catalogued workflow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CatalogEntry {
    /// Directory name; what `fabro run <slug>` takes and what runs record.
    pub slug:        String,
    /// `[workflow] name`, else the slug.
    pub name:        String,
    /// `[workflow] description`, else `[run] goal`.
    pub description: Option<String>,
    pub source:      WorkflowSource,
    pub toml_path:   PathBuf,
    pub graph_path:  PathBuf,
    /// The graph file as shown to people: relative to the project root for
    /// project workflows, absolute for user workflows.
    pub filename:    String,
}

impl WorkflowCatalog {
    /// A catalog over an explicit project workflows directory (with the
    /// project root its file names are shown relative to) and user workflows
    /// directory.
    pub(crate) fn new(
        project: Option<(PathBuf, PathBuf)>,
        user_workflows_dir: Option<PathBuf>,
    ) -> Self {
        let mut roots = Vec::new();
        if let Some((workflows_dir, project_root)) = project {
            roots.push(CatalogRoot {
                workflows_dir,
                source: WorkflowSource::Project,
                display_base: Some(project_root),
            });
        }
        if let Some(workflows_dir) = user_workflows_dir {
            roots.push(CatalogRoot {
                workflows_dir,
                source: WorkflowSource::User,
                display_base: None,
            });
        }
        Self { roots }
    }

    /// The catalog this server process serves: the project found from the
    /// working directory and the user's Fabro home.
    pub(crate) fn from_process_environment() -> Self {
        let project = std::env::current_dir()
            .ok()
            .and_then(|cwd| project_workflows_dir(&cwd));
        let user = fabro_config::Home::from_env().workflows_dir();
        Self::new(project, Some(user))
    }

    /// Every catalogued workflow, sorted by slug.
    pub(crate) fn list(&self) -> Vec<CatalogEntry> {
        let mut entries: Vec<CatalogEntry> = Vec::new();
        for root in &self.roots {
            for entry in root.entries() {
                if !entries.iter().any(|known| known.slug == entry.slug) {
                    entries.push(entry);
                }
            }
        }
        entries.sort_by(|a, b| a.slug.cmp(&b.slug));
        entries
    }

    /// The workflow with `slug`, if catalogued.
    pub(crate) fn find(&self, slug: &str) -> Option<CatalogEntry> {
        self.list().into_iter().find(|entry| entry.slug == slug)
    }
}

/// The project's workflows directory and the project root, found from `cwd`:
/// the `.fabro/` holding the nearest `project.toml`, else `cwd/.fabro/`.
fn project_workflows_dir(cwd: &Path) -> Option<(PathBuf, PathBuf)> {
    let fabro_root = match project::discover_project_config(cwd) {
        Ok(Some(config_path)) => config_path.parent()?.to_path_buf(),
        _ => cwd.join(".fabro"),
    };
    let workflows_dir = fabro_root.join("workflows");
    if !workflows_dir.is_dir() {
        return None;
    }
    let project_root = fabro_root.parent()?.to_path_buf();
    Some((workflows_dir, project_root))
}

impl CatalogRoot {
    #[expect(
        clippy::disallowed_methods,
        reason = "catalog scans are synchronous; handlers run them on the blocking pool"
    )]
    fn entries(&self) -> Vec<CatalogEntry> {
        let Ok(dir_entries) = std::fs::read_dir(&self.workflows_dir) else {
            return Vec::new();
        };
        dir_entries
            .filter_map(Result::ok)
            .filter_map(|dir_entry| {
                let path = dir_entry.path();
                let toml_path = path.join(WORKFLOW_TOML);
                if !path.is_dir() || !toml_path.is_file() {
                    return None;
                }
                let slug = dir_entry.file_name().to_str()?.to_string();
                Some(self.entry(slug, toml_path))
            })
            .collect()
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "catalog scans are synchronous; handlers run them on the blocking pool"
    )]
    fn entry(&self, slug: String, toml_path: PathBuf) -> CatalogEntry {
        let table = std::fs::read_to_string(&toml_path)
            .ok()
            .and_then(|content| content.parse::<toml::Table>().ok())
            .unwrap_or_default();
        let workflow = table.get("workflow").and_then(toml::Value::as_table);
        let workflow_str = |key: &str| {
            workflow
                .and_then(|workflow| workflow.get(key))
                .and_then(toml::Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
        };
        let goal = table
            .get("run")
            .and_then(toml::Value::as_table)
            .and_then(|run| run.get("goal"))
            .and_then(toml::Value::as_str)
            .map(str::trim)
            .filter(|goal| !goal.is_empty())
            .map(str::to_string);

        let graph_relative = workflow_str("graph").unwrap_or_else(|| DEFAULT_GRAPH.to_string());
        let graph_path = fabro_config::run::resolve_graph_path(&toml_path, &graph_relative);
        let filename = self
            .display_base
            .as_deref()
            .and_then(|base| graph_path.strip_prefix(base).ok())
            .unwrap_or(&graph_path)
            .display()
            .to_string();

        CatalogEntry {
            name: workflow_str("name").unwrap_or_else(|| slug.clone()),
            description: workflow_str("description").or(goal),
            source: self.source,
            toml_path,
            graph_path,
            filename,
            slug,
        }
    }
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::disallowed_methods,
        reason = "catalog tests write isolated workflow fixtures synchronously"
    )]

    use std::fs;

    use tempfile::TempDir;

    use super::*;

    fn write_workflow(dir: &Path, slug: &str, toml: &str) {
        let workflow_dir = dir.join(slug);
        fs::create_dir_all(&workflow_dir).unwrap();
        fs::write(workflow_dir.join(WORKFLOW_TOML), toml).unwrap();
        fs::write(workflow_dir.join(DEFAULT_GRAPH), "digraph G {}\n").unwrap();
    }

    fn project_fixture() -> (TempDir, PathBuf) {
        let tmp = TempDir::new().unwrap();
        let fabro_root = tmp.path().join(".fabro");
        fs::create_dir_all(fabro_root.join("workflows")).unwrap();
        fs::write(fabro_root.join("project.toml"), "_version = 1\n").unwrap();
        let workflows = fabro_root.join("workflows");
        (tmp, workflows)
    }

    #[test]
    fn lists_project_workflows_with_name_description_and_relative_filename() {
        let (tmp, workflows) = project_fixture();
        write_workflow(
            &workflows,
            "agent-skills",
            r#"_version = 1
[workflow]
name = "Agent Skills"
description = "Triage -> Ship"
graph = "workflow.fabro"
"#,
        );
        write_workflow(
            &workflows,
            "hello",
            "_version = 1\n[run]\ngoal = \"Say hello\"\n",
        );

        let catalog =
            WorkflowCatalog::new(Some((workflows.clone(), tmp.path().to_path_buf())), None);
        let entries = catalog.list();

        assert_eq!(
            entries.iter().map(|e| e.slug.as_str()).collect::<Vec<_>>(),
            ["agent-skills", "hello"]
        );
        assert_eq!(entries[0].name, "Agent Skills");
        assert_eq!(entries[0].description.as_deref(), Some("Triage -> Ship"));
        assert_eq!(entries[0].source, WorkflowSource::Project);
        assert_eq!(
            entries[0].filename,
            Path::new(".fabro/workflows/agent-skills/workflow.fabro")
                .display()
                .to_string()
        );
        assert_eq!(
            entries[0].graph_path,
            workflows.join("agent-skills").join(DEFAULT_GRAPH)
        );
        assert_eq!(entries[1].name, "hello");
        assert_eq!(entries[1].description.as_deref(), Some("Say hello"));
    }

    #[test]
    fn skips_directories_without_workflow_toml_and_honours_custom_graph() {
        let (tmp, workflows) = project_fixture();
        fs::create_dir_all(workflows.join("notes")).unwrap();
        fs::write(workflows.join("README.md"), "not a workflow").unwrap();
        write_workflow(
            &workflows,
            "custom",
            "_version = 1\n[workflow]\ngraph = \"graphs/main.fabro\"\n",
        );

        let catalog =
            WorkflowCatalog::new(Some((workflows.clone(), tmp.path().to_path_buf())), None);
        let entries = catalog.list();

        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].graph_path,
            workflows.join("custom").join("graphs/main.fabro")
        );
    }

    #[test]
    fn broken_workflow_toml_still_lists_under_its_slug() {
        let (tmp, workflows) = project_fixture();
        write_workflow(&workflows, "broken", "this is = = not toml");

        let catalog =
            WorkflowCatalog::new(Some((workflows, tmp.path().to_path_buf())), None);
        let entry = catalog.find("broken").expect("broken workflow should list");

        assert_eq!(entry.name, "broken");
        assert_eq!(entry.description, None);
    }

    #[test]
    fn project_workflows_hide_user_workflows_with_the_same_slug() {
        let (tmp, workflows) = project_fixture();
        let user = TempDir::new().unwrap();
        write_workflow(
            &workflows,
            "shared",
            "_version = 1\n[run]\ngoal = \"project\"\n",
        );
        write_workflow(user.path(), "shared", "_version = 1\n[run]\ngoal = \"user\"\n");
        write_workflow(user.path(), "mine", "_version = 1\n");

        let catalog = WorkflowCatalog::new(
            Some((workflows, tmp.path().to_path_buf())),
            Some(user.path().to_path_buf()),
        );
        let entries = catalog.list();

        assert_eq!(
            entries
                .iter()
                .map(|e| (e.slug.as_str(), e.source))
                .collect::<Vec<_>>(),
            [
                ("mine", WorkflowSource::User),
                ("shared", WorkflowSource::Project)
            ]
        );
        assert_eq!(entries[1].description.as_deref(), Some("project"));
        assert_eq!(
            entries[0].filename,
            user.path().join("mine").join(DEFAULT_GRAPH).display().to_string()
        );
    }

    #[test]
    fn find_does_not_resolve_paths_outside_the_catalog() {
        let (tmp, workflows) = project_fixture();
        write_workflow(&workflows, "hello", "_version = 1\n");
        let catalog =
            WorkflowCatalog::new(Some((workflows, tmp.path().to_path_buf())), None);

        assert!(catalog.find("hello").is_some());
        assert!(catalog.find("../workflows/hello").is_none());
        assert!(catalog.find("missing").is_none());
    }

    #[test]
    fn project_dir_is_discovered_from_a_nested_working_directory() {
        let (tmp, workflows) = project_fixture();
        let nested = tmp.path().join("src").join("deep");
        fs::create_dir_all(&nested).unwrap();

        assert_eq!(
            project_workflows_dir(&nested),
            Some((workflows, tmp.path().to_path_buf()))
        );
    }

    #[test]
    fn missing_project_dir_yields_no_project_root() {
        let tmp = TempDir::new().unwrap();
        assert_eq!(project_workflows_dir(tmp.path()), None);
    }
}
