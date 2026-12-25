//! What a workspace holds that cleanup has to decide about.

use std::collections::BTreeSet;

use super::files::{self, Found};
use crate::checkpoint::Site;

/// The paths stages hand work to each other on. Exact paths only: other
/// files beside them are never candidates.
pub const KNOWN_PATHS: &[&str] = &[
    "tasks/plan.md",
    "tasks/todo.md",
    "tasks/questions.md",
    "tasks/answers.md",
    "tasks/triage.md",
    "tasks/verify.md",
    "tasks/review.md",
    "tasks/fix-rounds.md",
    "tasks/adr.md",
    "tasks/docs.md",
    "tasks/pr-body.md",
    "tasks/ship/security-auditor.md",
    "tasks/ship/test-engineer.md",
];

/// The known paths plus the ones the run declares, each once.
#[must_use]
pub fn candidate_paths(declared: &[String]) -> BTreeSet<String> {
    KNOWN_PATHS
        .iter()
        .map(ToString::to_string)
        .chain(declared.iter().cloned())
        .collect()
}

/// The candidates present in the workspace. A path that cannot be checked is
/// reported as `Err`.
pub async fn inventory(
    site: &Site,
    declared: &[String],
) -> Vec<(String, Result<Found, files::FileError>)> {
    let mut present = Vec::new();
    for path in candidate_paths(declared) {
        match files::probe(site, &path).await {
            Ok(Found::Missing) => {}
            found => present.push((path, found)),
        }
    }
    present
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleanup::safe;

    /// Records name paths redacted, and a resumed run hides them again by
    /// that name.
    #[test]
    fn redaction_leaves_every_known_path_as_it_is() {
        for path in KNOWN_PATHS {
            assert_eq!(safe(path), *path);
        }
    }
}
