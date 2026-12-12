//! Known subscription CLI agents that Fabro can drive through the ACP backend.
//!
//! Fabro does not shell out to vendor CLIs itself: an agent node with
//! `backend="acp"` launches an Agent Client Protocol (ACP) stdio process, and
//! that process owns its own login. The vendor CLIs below either speak ACP
//! natively (`agy acp`, `gemini --acp`) or through a published adapter
//! (`claude-agent-acp`, `codex-acp`) that reuses the CLI's own sign-in, so a
//! node can run on an existing Claude, ChatGPT or Google subscription instead
//! of a per-token API key.
//!
//! This module is the catalogue `fabro doctor` uses to report which of those
//! agents are installed on the host, together with the exact `acp.command`
//! to paste into a workflow node.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use fabro_static::EnvVars;
use fabro_util::check_report::{CheckDetail, CheckResult, CheckStatus};

/// One CLI agent that can run as an ACP stdio process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AcpAgentPreset {
    /// Human-readable product name.
    pub(crate) name:         &'static str,
    /// The executable that must be on `PATH` where the run's sandbox runs.
    pub(crate) binary:       &'static str,
    /// The value for the node's `acp.command` attribute.
    pub(crate) acp_command:  &'static str,
    /// Formatted instruction for installing the executable.
    pub(crate) install_hint: &'static str,
    /// Formatted instruction for signing in with the subscription the agent
    /// should bill.
    pub(crate) login_hint:   &'static str,
}

/// The subscription CLI agents Fabro documents, in display order.
pub(crate) const ACP_AGENT_PRESETS: &[AcpAgentPreset] = &[
    AcpAgentPreset {
        name:         "Claude Code",
        binary:       "claude-agent-acp",
        acp_command:  "claude-agent-acp",
        install_hint: "install with `npm install -g @agentclientprotocol/claude-agent-acp`",
        login_hint:   "sign in with `claude auth login`",
    },
    AcpAgentPreset {
        name:         "OpenAI Codex",
        binary:       "codex-acp",
        acp_command:  "codex-acp",
        install_hint: "install with `npm install -g @agentclientprotocol/codex-acp`",
        login_hint:   "sign in with `codex login`",
    },
    AcpAgentPreset {
        name:         "Google Antigravity",
        binary:       "agy",
        acp_command:  "agy acp",
        install_hint: "install the Antigravity CLI (agy 1.5.0 or later)",
        login_hint:   "sign in with `agy acp --login`",
    },
    AcpAgentPreset {
        name:         "Gemini CLI",
        binary:       "gemini",
        acp_command:  "gemini --acp",
        install_hint: "install with `npm install -g @google/gemini-cli`",
        login_hint:   "run `gemini` and choose \"Login with Google\"",
    },
];

/// Find `binary` in the directories of a `PATH`-style value.
///
/// Returns the first candidate that exists as an executable file. On Windows
/// the `.exe` and `.cmd` shims npm installs are tried as well.
pub(crate) fn find_on_path(binary: &str, path_var: Option<&OsStr>) -> Option<PathBuf> {
    let path_var = path_var?;
    std::env::split_paths(path_var).find_map(|dir| candidate_in(&dir, binary))
}

fn candidate_in(dir: &Path, binary: &str) -> Option<PathBuf> {
    let suffixes: &[&str] = if cfg!(windows) {
        &["", ".exe", ".cmd"]
    } else {
        &[""]
    };
    suffixes
        .iter()
        .map(|suffix| dir.join(format!("{binary}{suffix}")))
        .find(|candidate| is_executable(candidate))
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;

    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// Report which subscription CLI agents are on this process's `PATH`.
///
/// The doctor runs beside the CLI, so this describes the host where a `local`
/// environment would launch the agents; Docker and Daytona sandboxes need the
/// agents in their image instead.
#[expect(
    clippy::disallowed_methods,
    reason = "Doctor reads the documented PATH variable to locate host executables."
)]
pub(crate) fn check_installed_acp_agents() -> CheckResult {
    check_acp_agents(std::env::var_os(EnvVars::PATH).as_deref())
}

/// Report which subscription CLI agents are installed on this host.
///
/// The check is informational: a missing agent is only a problem for a
/// workflow that names it, so the status is `Pass` either way and missing
/// agents are listed as warning details with their install command.
pub(crate) fn check_acp_agents(path_var: Option<&OsStr>) -> CheckResult {
    let mut details = Vec::with_capacity(ACP_AGENT_PRESETS.len());
    let mut installed = 0usize;

    for preset in ACP_AGENT_PRESETS {
        match find_on_path(preset.binary, path_var) {
            Some(found) => {
                installed += 1;
                details.push(CheckDetail::new(format!(
                    "{}: {} (acp.command=\"{}\", {})",
                    preset.name,
                    found.display(),
                    preset.acp_command,
                    preset.login_hint
                )));
            }
            None => details.push(CheckDetail {
                text: format!(
                    "{}: `{}` not found on PATH; {}",
                    preset.name, preset.binary, preset.install_hint
                ),
                warn: true,
            }),
        }
    }

    let summary = if installed == 0 {
        "none installed (optional)".to_string()
    } else {
        format!("{installed} of {} installed", ACP_AGENT_PRESETS.len())
    };

    CheckResult {
        name: "Subscription CLI agents (ACP)".to_string(),
        status: CheckStatus::Pass,
        summary,
        details,
        remediation: None,
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::*;

    #[expect(
        clippy::disallowed_methods,
        reason = "unit test stages fake executables with sync std::fs"
    )]
    fn touch(dir: &Path, name: &str, executable: bool) {
        let path = dir.join(name);
        std::fs::write(&path, b"").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            let mode = if executable { 0o755 } else { 0o644 };
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        }
        #[cfg(not(unix))]
        let _ = executable;
    }

    #[test]
    fn presets_have_unique_binaries_and_commands_starting_with_binary() {
        for (index, preset) in ACP_AGENT_PRESETS.iter().enumerate() {
            assert_eq!(
                preset.acp_command.split_whitespace().next(),
                Some(preset.binary),
                "{} command should launch {}",
                preset.name,
                preset.binary
            );
            assert!(
                ACP_AGENT_PRESETS[index + 1..]
                    .iter()
                    .all(|other| other.binary != preset.binary),
                "duplicate binary {}",
                preset.binary
            );
        }
    }

    #[test]
    fn find_on_path_returns_first_match() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        touch(second.path(), "codex-acp", true);
        let path_var =
            std::env::join_paths([first.path(), second.path()]).expect("valid PATH entries");

        let found = find_on_path("codex-acp", Some(path_var.as_os_str()));
        assert_eq!(found, Some(second.path().join("codex-acp")));
        assert_eq!(find_on_path("agy", Some(path_var.as_os_str())), None);
    }

    #[cfg(unix)]
    #[test]
    fn find_on_path_skips_non_executable_files() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        touch(first.path(), "codex-acp", false);
        touch(second.path(), "codex-acp", true);
        touch(first.path(), "agy", false);
        let path_var =
            std::env::join_paths([first.path(), second.path()]).expect("valid PATH entries");

        assert_eq!(
            find_on_path("codex-acp", Some(path_var.as_os_str())),
            Some(second.path().join("codex-acp"))
        );
        assert_eq!(find_on_path("agy", Some(path_var.as_os_str())), None);
    }

    #[test]
    fn find_on_path_without_path_is_none() {
        assert_eq!(find_on_path("agy", None), None);
    }

    #[test]
    fn check_reports_installed_and_missing_agents() {
        let dir = tempfile::tempdir().unwrap();
        touch(dir.path(), "claude-agent-acp", true);
        touch(dir.path(), "gemini", true);
        let path_var = OsString::from(dir.path());

        let result = check_acp_agents(Some(path_var.as_os_str()));
        assert_eq!(result.status, CheckStatus::Pass);
        assert_eq!(result.summary, "2 of 4 installed");

        let claude = &result.details[0];
        assert!(!claude.warn);
        assert!(claude.text.contains("acp.command=\"claude-agent-acp\""));
        assert!(claude.text.contains("sign in with `claude auth login`"));

        let codex = &result.details[1];
        assert!(codex.warn);
        assert!(
            codex
                .text
                .contains("install with `npm install -g @agentclientprotocol/codex-acp`")
        );

        let antigravity = &result.details[2];
        assert!(antigravity.warn);
        assert!(
            antigravity
                .text
                .ends_with("not found on PATH; install the Antigravity CLI (agy 1.5.0 or later)")
        );

        let gemini = &result.details[3];
        assert!(!gemini.warn);
        assert!(gemini.text.contains("acp.command=\"gemini --acp\""));
        assert!(
            gemini
                .text
                .contains("run `gemini` and choose \"Login with Google\"")
        );
    }

    #[test]
    fn check_with_nothing_installed_still_passes() {
        let dir = tempfile::tempdir().unwrap();
        let path_var = OsString::from(dir.path());

        let result = check_acp_agents(Some(path_var.as_os_str()));
        assert_eq!(result.status, CheckStatus::Pass);
        assert_eq!(result.summary, "none installed (optional)");
        assert!(result.details.iter().all(|detail| detail.warn));
    }
}
