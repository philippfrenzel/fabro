//! The temporary outputs a run's stages leave at the candidate paths: what a
//! later run needs to know to prove a file stale.

use std::collections::HashSet;

use fabro_types::BlobHash;

use super::files::Found;
use super::inventory;
use crate::checkpoint::Site;

/// One version of a temporary output as it stands in the workspace.
#[derive(Debug)]
pub struct Output {
    pub path:        String,
    pub fingerprint: BlobHash,
    pub content:     Vec<u8>,
}

/// The candidate files of the workspace that are this run's own work:
/// `baseline` holds what was there when the workspace was released, which
/// the run never claims.
pub async fn outputs(
    site: &Site,
    declared: &[String],
    baseline: &HashSet<(String, BlobHash)>,
) -> Vec<Output> {
    inventory::inventory(site, declared)
        .await
        .into_iter()
        .filter_map(|(path, found)| {
            let Ok(Found::File(content)) = found else {
                return None;
            };
            let fingerprint = BlobHash::new(&content);
            (!baseline.contains(&(path.clone(), fingerprint))).then_some(Output {
                path,
                fingerprint,
                content,
            })
        })
        .collect()
}

/// What the file at `path` is for: a known path's file name, or a declared
/// output.
#[must_use]
pub fn purpose(path: &str) -> String {
    if inventory::KNOWN_PATHS.contains(&path) {
        let name = path.rsplit('/').next().unwrap_or(path);
        name.strip_suffix(".md").unwrap_or(name).to_string()
    } else {
        "declared".to_string()
    }
}

/// The issue a handover file names on its `Source issue: #<number>` line.
#[must_use]
pub fn source_issue(content: &[u8]) -> Option<u64> {
    String::from_utf8_lossy(content).lines().find_map(|line| {
        let rest = line.trim().strip_prefix("Source issue: #")?;
        rest.split(|c: char| !c.is_ascii_digit())
            .next()?
            .parse()
            .ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_issue_and_the_purpose_are_read_off_the_file() {
        assert_eq!(
            source_issue(b"# Plan\nSource issue: #38 Add cleanup\n"),
            Some(38)
        );
        assert_eq!(source_issue(b"# Plan\nsee #38\n"), None);
        assert_eq!(purpose("tasks/ship/test-engineer.md"), "test-engineer");
        assert_eq!(purpose("notes/scratch.md"), "declared");
    }
}
