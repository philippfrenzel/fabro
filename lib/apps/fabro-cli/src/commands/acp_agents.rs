//! The `fabro doctor` report on subscription CLI agents.
//!
//! The catalogue and the executable lookup live in `fabro_util::acp_agents`,
//! shared with the server's `GET /api/v1/acp-agents`. This module only formats
//! that detection as a doctor check: which agents are on the host's `PATH`,
//! and the exact `acp.command` to paste into a workflow node.

use std::ffi::OsStr;

use fabro_static::EnvVars;
use fabro_util::acp_agents::{self, ACP_AGENT_PRESETS};
use fabro_util::check_report::{CheckDetail, CheckResult, CheckStatus};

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

    for agent in acp_agents::detect_acp_agents(path_var) {
        let preset = agent.preset;
        match agent.path {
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
    use std::path::Path;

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
        assert!(claude.text.starts_with(&format!(
            "Claude Code: {} (",
            dir.path().join("claude-agent-acp").display()
        )));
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
        assert_eq!(result.details.len(), 4);
        assert!(result.details.iter().all(|detail| detail.warn));
    }
}
