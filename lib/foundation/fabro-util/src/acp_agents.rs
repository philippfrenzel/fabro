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
//! This module is the one catalogue and executable lookup behind both
//! `fabro doctor` and the server's `GET /api/v1/acp-agents`, so the two always
//! agree on which agents a given `PATH` holds. Callers pass the `PATH` of
//! their own process; nothing here reads the environment or runs an agent.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

/// One CLI agent that can run as an ACP stdio process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcpAgentPreset {
    /// Human-readable product name.
    pub name:         &'static str,
    /// The executable that must be on `PATH` where the run's sandbox runs.
    pub binary:       &'static str,
    /// The value for the node's `acp.command` attribute.
    pub acp_command:  &'static str,
    /// Formatted instruction for installing the executable.
    pub install_hint: &'static str,
    /// Formatted instruction for signing in with the subscription the agent
    /// should bill.
    pub login_hint:   &'static str,
}

/// The subscription CLI agents Fabro documents, in display order.
pub const ACP_AGENT_PRESETS: &[AcpAgentPreset] = &[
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

/// Where one preset's executable was found on a `PATH`, if anywhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcpAgentDetection {
    /// The catalogue entry this result describes.
    pub preset: AcpAgentPreset,
    /// The first matching executable, or `None` when the agent is missing.
    pub path:   Option<PathBuf>,
}

impl AcpAgentDetection {
    /// Whether the preset's executable was found.
    ///
    /// This says nothing about the agent's version, ACP support or sign-in.
    #[must_use]
    pub fn installed(&self) -> bool {
        self.path.is_some()
    }
}

/// Look up every preset on a `PATH`-style value, in catalogue order.
///
/// Always returns one entry per preset; an unset `PATH` yields all missing.
#[must_use]
pub fn detect_acp_agents(path_var: Option<&OsStr>) -> Vec<AcpAgentDetection> {
    ACP_AGENT_PRESETS
        .iter()
        .map(|preset| AcpAgentDetection {
            preset: *preset,
            path:   find_on_path(preset.binary, path_var),
        })
        .collect()
}

/// Find `binary` in the directories of a `PATH`-style value.
///
/// Returns the first candidate that exists as an executable file. On Windows
/// the `.exe` and `.cmd` shims npm installs are tried as well.
///
/// Empty `PATH` segments (`""`, a leading or trailing separator, a doubled
/// one) are skipped. A shell reads them as the current directory, but they
/// are nearly always an accident, and honouring them would report whatever
/// happens to sit in the directory the caller was started from. `binary` must
/// be a single file name: anything with a separator, `.`, `..` or an absolute
/// path is never found, so a lookup cannot leave the `PATH` directories.
#[must_use]
pub fn find_on_path(binary: &str, path_var: Option<&OsStr>) -> Option<PathBuf> {
    if !is_single_file_name(binary) {
        return None;
    }
    let path_var = path_var?;
    std::env::split_paths(path_var)
        .filter(|dir| !dir.as_os_str().is_empty())
        .find_map(|dir| candidate_in(&dir, binary))
}

/// Whether `binary` names one file, with no directory part.
fn is_single_file_name(binary: &str) -> bool {
    let mut components = Path::new(binary).components();
    matches!(
        (components.next(), components.next()),
        (Some(Component::Normal(name)), None) if name == OsStr::new(binary)
    )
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
    fn presets_keep_the_documented_names_commands_and_hints() {
        let rows: Vec<_> = ACP_AGENT_PRESETS
            .iter()
            .map(|preset| {
                (
                    preset.name,
                    preset.acp_command,
                    preset.install_hint,
                    preset.login_hint,
                )
            })
            .collect();

        assert_eq!(rows, vec![
            (
                "Claude Code",
                "claude-agent-acp",
                "install with `npm install -g @agentclientprotocol/claude-agent-acp`",
                "sign in with `claude auth login`",
            ),
            (
                "OpenAI Codex",
                "codex-acp",
                "install with `npm install -g @agentclientprotocol/codex-acp`",
                "sign in with `codex login`",
            ),
            (
                "Google Antigravity",
                "agy acp",
                "install the Antigravity CLI (agy 1.5.0 or later)",
                "sign in with `agy acp --login`",
            ),
            (
                "Gemini CLI",
                "gemini --acp",
                "install with `npm install -g @google/gemini-cli`",
                "run `gemini` and choose \"Login with Google\"",
            ),
        ]);
    }

    #[test]
    fn find_on_path_returns_first_match() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let third = tempfile::tempdir().unwrap();
        touch(second.path(), "codex-acp", true);
        touch(third.path(), "codex-acp", true);
        let path_var = std::env::join_paths([first.path(), second.path(), third.path()])
            .expect("valid PATH entries");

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
    fn find_on_path_skips_a_directory_named_like_the_binary() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        std::fs::create_dir(first.path().join("gemini")).unwrap();
        touch(second.path(), "gemini", true);
        let path_var =
            std::env::join_paths([first.path(), second.path()]).expect("valid PATH entries");

        assert_eq!(
            find_on_path("gemini", Some(path_var.as_os_str())),
            Some(second.path().join("gemini"))
        );
    }

    #[cfg(windows)]
    #[test]
    fn find_on_path_tries_the_bare_name_then_exe_then_cmd() {
        let dir = tempfile::tempdir().unwrap();
        touch(dir.path(), "codex-acp.cmd", true);
        let path_var = OsString::from(dir.path());
        assert_eq!(
            find_on_path("codex-acp", Some(path_var.as_os_str())),
            Some(dir.path().join("codex-acp.cmd"))
        );

        touch(dir.path(), "codex-acp.exe", true);
        assert_eq!(
            find_on_path("codex-acp", Some(path_var.as_os_str())),
            Some(dir.path().join("codex-acp.exe"))
        );

        touch(dir.path(), "codex-acp", true);
        assert_eq!(
            find_on_path("codex-acp", Some(path_var.as_os_str())),
            Some(dir.path().join("codex-acp"))
        );
    }

    /// Stage an executable under a name no other file has, in the directory
    /// the test process runs in. The file is removed when the guard drops.
    #[cfg(unix)]
    fn executable_in_working_directory() -> (tempfile::NamedTempFile, String) {
        use std::os::unix::fs::PermissionsExt;

        let file = tempfile::Builder::new()
            .prefix("fabro-acp-cwd-probe-")
            .tempfile_in(".")
            .unwrap();
        std::fs::set_permissions(file.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
        let name = file
            .path()
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap()
            .to_string();
        (file, name)
    }

    #[cfg(unix)]
    #[test]
    fn find_on_path_ignores_the_working_directory_for_an_empty_path() {
        let (_guard, name) = executable_in_working_directory();

        assert_eq!(find_on_path(&name, Some(OsStr::new(""))), None);
    }

    #[cfg(unix)]
    #[test]
    fn find_on_path_ignores_the_working_directory_for_empty_segments() {
        let (_guard, name) = executable_in_working_directory();
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().to_str().unwrap();

        for path_var in [
            format!(":{dir}"),
            format!("{dir}:"),
            format!("{dir}::{dir}"),
        ] {
            assert_eq!(
                find_on_path(&name, Some(OsStr::new(&path_var))),
                None,
                "PATH={path_var}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn find_on_path_still_searches_directories_beside_an_empty_segment() {
        let dir = tempfile::tempdir().unwrap();
        touch(dir.path(), "codex-acp", true);
        let path_var = format!(":{}:", dir.path().to_str().unwrap());

        assert_eq!(
            find_on_path("codex-acp", Some(OsStr::new(&path_var))),
            Some(dir.path().join("codex-acp"))
        );
    }

    #[test]
    fn find_on_path_rejects_names_that_are_not_a_single_file_name() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        touch(&dir.path().join("sub"), "tool", true);
        touch(dir.path(), "tool", true);
        let nested = dir.path().join("sub");
        let path_var = std::env::join_paths([dir.path(), nested.as_path()]).unwrap();
        let path_var = Some(path_var.as_os_str());
        let absolute = dir.path().join("tool");

        for binary in [
            "sub/tool",
            "../tool",
            "./tool",
            "",
            ".",
            "..",
            absolute.to_str().unwrap(),
        ] {
            assert_eq!(find_on_path(binary, path_var), None, "binary={binary:?}");
        }
        assert_eq!(find_on_path("tool", path_var), Some(absolute.clone()));
    }

    #[test]
    fn detect_reports_four_missing_agents_for_an_empty_path() {
        let detected = detect_acp_agents(Some(OsStr::new("")));

        assert_eq!(detected.len(), 4);
        assert!(detected.iter().all(|agent| !agent.installed()));
    }

    #[test]
    fn find_on_path_without_path_is_none() {
        assert_eq!(find_on_path("agy", None), None);
    }

    #[test]
    fn detect_reports_every_preset_in_catalogue_order() {
        let dir = tempfile::tempdir().unwrap();
        touch(dir.path(), "claude-agent-acp", true);
        touch(dir.path(), "gemini", true);
        let path_var = OsString::from(dir.path());

        let detected = detect_acp_agents(Some(path_var.as_os_str()));

        let presets: Vec<_> = detected.iter().map(|agent| agent.preset).collect();
        assert_eq!(presets, ACP_AGENT_PRESETS);
        let paths: Vec<_> = detected.iter().map(|agent| agent.path.clone()).collect();
        assert_eq!(paths, vec![
            Some(dir.path().join("claude-agent-acp")),
            None,
            None,
            Some(dir.path().join("gemini")),
        ]);
        let installed: Vec<_> = detected.iter().map(AcpAgentDetection::installed).collect();
        assert_eq!(installed, vec![true, false, false, true]);
    }

    #[test]
    fn detect_reports_four_missing_agents_for_an_empty_directory() {
        let dir = tempfile::tempdir().unwrap();
        let path_var = OsString::from(dir.path());

        let detected = detect_acp_agents(Some(path_var.as_os_str()));

        assert_eq!(detected.len(), 4);
        assert!(detected.iter().all(|agent| !agent.installed()));
    }

    #[test]
    fn detect_reports_four_missing_agents_without_a_path() {
        let detected = detect_acp_agents(None);

        assert_eq!(detected.len(), 4);
        assert!(detected.iter().all(|agent| agent.path.is_none()));
    }
}
