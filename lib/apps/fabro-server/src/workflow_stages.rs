//! The stages of a catalogued workflow as people read them on the workflow
//! page: each node's label, the agent it runs on, and the prompt or script it
//! is given, so the prompts, skills and personas a workflow uses can be read
//! without opening its files.
//!
//! File prompts (`prompt="@prompts/x.md"`) resolve against the graph file's
//! directory, as the run bundler resolves them. Only files inside the
//! workflow's own directory are read: a reference that leaves it is listed
//! with its file name but without content, so the page never serves arbitrary
//! files from the server's disk.
//!
//! Reading is synchronous file I/O: async callers run it on the blocking pool.

use std::path::{Path, PathBuf};

use fabro_api::types::WorkflowStage;
use fabro_dot::{GraphNode, ParseError, WorkflowGraph};

/// Shapes of the start and exit nodes, which are not stages.
const TERMINAL_SHAPES: [&str; 2] = ["Mdiamond", "Msquare"];

/// The stages of the graph `dot`, read from `graph_path`, whose prompt files
/// may come from `workflow_dir`.
pub(crate) fn workflow_stages(
    dot: &str,
    graph_path: &Path,
    workflow_dir: &Path,
) -> Result<Vec<WorkflowStage>, ParseError> {
    let graph = WorkflowGraph::parse(&graph_path.display().to_string(), dot)?;
    let acp_default = (graph.graph_attr("backend") == Some("acp"))
        .then(|| graph.graph_attr("acp.command"))
        .flatten();
    let graph_dir = graph_path.parent().unwrap_or(workflow_dir);
    Ok(graph
        .nodes()
        .filter(|node| !is_terminal(*node))
        .map(|node| stage(node, acp_default, graph_dir, workflow_dir))
        .collect())
}

fn is_terminal(node: GraphNode<'_>) -> bool {
    node.attr("shape")
        .is_some_and(|shape| TERMINAL_SHAPES.contains(&shape))
        || matches!(node.id(), "start" | "exit")
}

fn stage(
    node: GraphNode<'_>,
    acp_default: Option<&str>,
    graph_dir: &Path,
    workflow_dir: &Path,
) -> WorkflowStage {
    let raw_prompt = node.attr("prompt").filter(|prompt| !prompt.is_empty());
    let (prompt_file, prompt) = match raw_prompt {
        Some(prompt) => match prompt.strip_prefix('@') {
            Some(reference) => (
                Some(reference.to_string()),
                read_prompt_file(graph_dir, workflow_dir, reference),
            ),
            None => (None, Some(prompt.to_string())),
        },
        None => (None, None),
    };
    let script = node
        .attr("script")
        .or_else(|| node.attr("tool_command"))
        .filter(|script| !script.is_empty())
        .map(str::to_string);
    // Gates and command stages run no agent, whatever the graph default is.
    let runs_agent = script.is_none() && node.attr("shape") != Some("hexagon");
    let agent = node
        .attr("acp.command")
        .or(acp_default.filter(|_| runs_agent))
        .or_else(|| node.attr("model"))
        .map(str::to_string);
    WorkflowStage {
        id: node.id().to_string(),
        label: node.attr("label").unwrap_or(node.id()).to_string(),
        shape: node.attr("shape").map(str::to_string),
        class: node.attr("class").map(str::to_string),
        agent,
        prompt_file,
        prompt,
        script,
    }
}

/// The prompt file's content, when it lies inside `workflow_dir`.
#[expect(
    clippy::disallowed_methods,
    reason = "runs on the blocking pool; see the module docs"
)]
fn read_prompt_file(graph_dir: &Path, workflow_dir: &Path, reference: &str) -> Option<String> {
    let path = contained_path(graph_dir, workflow_dir, reference)?;
    std::fs::read_to_string(path).ok()
}

/// `reference` resolved against `graph_dir`, when the file exists and its
/// real path stays inside `workflow_dir`.
#[expect(
    clippy::disallowed_methods,
    reason = "runs on the blocking pool; see the module docs"
)]
fn contained_path(graph_dir: &Path, workflow_dir: &Path, reference: &str) -> Option<PathBuf> {
    let root = std::fs::canonicalize(workflow_dir).ok()?;
    let path = std::fs::canonicalize(graph_dir.join(reference)).ok()?;
    path.starts_with(&root).then_some(path)
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::disallowed_methods,
        reason = "tests write isolated workflow fixtures synchronously"
    )]

    use std::fs;

    use tempfile::TempDir;

    use super::*;

    const GRAPH: &str = r#"digraph Skills {
    graph [backend="acp", acp.command="claude-agent-acp"]
    start [shape=Mdiamond]
    exit  [shape=Msquare]
    setup [label="Install skills", script="echo hi"]
    plan  [label="Plan", acp.command="codex-acp", prompt="@prompts/plan.md"]
    build [prompt="Build it"]
    gate  [shape=hexagon, label="Approve?"]
    leak  [prompt="@../secret.md"]
    start -> setup -> plan -> build -> gate -> leak -> exit
}
"#;

    fn fixture() -> (TempDir, PathBuf, PathBuf) {
        let tmp = TempDir::new().unwrap();
        let dir = tmp.path().join("skills");
        fs::create_dir_all(dir.join("prompts")).unwrap();
        fs::write(dir.join("prompts/plan.md"), "Follow **planning**.").unwrap();
        fs::write(tmp.path().join("secret.md"), "secret").unwrap();
        let graph_path = dir.join("workflow.fabro");
        fs::write(&graph_path, GRAPH).unwrap();
        (tmp, graph_path, dir)
    }

    #[test]
    fn lists_stages_with_agents_prompts_and_scripts() {
        let (_tmp, graph_path, dir) = fixture();

        let stages = workflow_stages(GRAPH, &graph_path, &dir).unwrap();

        let ids: Vec<_> = stages.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["setup", "plan", "build", "gate", "leak"]);

        let setup = &stages[0];
        assert_eq!(setup.label, "Install skills");
        assert_eq!(setup.script.as_deref(), Some("echo hi"));
        assert_eq!(setup.agent, None);

        let plan = &stages[1];
        assert_eq!(plan.agent.as_deref(), Some("codex-acp"));
        assert_eq!(plan.prompt_file.as_deref(), Some("prompts/plan.md"));
        assert_eq!(plan.prompt.as_deref(), Some("Follow **planning**."));

        let build = &stages[2];
        assert_eq!(build.label, "build");
        assert_eq!(build.agent.as_deref(), Some("claude-agent-acp"));
        assert_eq!(build.prompt_file, None);
        assert_eq!(build.prompt.as_deref(), Some("Build it"));

        let gate = &stages[3];
        assert_eq!(gate.shape.as_deref(), Some("hexagon"));
        assert_eq!(gate.agent, None);
    }

    #[test]
    fn does_not_read_prompt_files_outside_the_workflow_directory() {
        let (_tmp, graph_path, dir) = fixture();

        let stages = workflow_stages(GRAPH, &graph_path, &dir).unwrap();

        let leak = stages.iter().find(|s| s.id == "leak").unwrap();
        assert_eq!(leak.prompt_file.as_deref(), Some("../secret.md"));
        assert_eq!(leak.prompt, None);
    }
}
