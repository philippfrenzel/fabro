//! Where a run's work comes from: the repository it targets and the GitHub
//! issue it was started for.
//!
//! The issue is handed over as run labels by whatever starts the run (a
//! webhook service, `fabro run --label`, the API). Labels are part of the
//! run's spec, so retries, forks and resumes keep them. Nothing here infers an
//! issue from a branch name, a goal or a number alone.

use std::collections::HashMap;

use crate::{GitHubRepositorySlug, RunSpec, RunTarget};

/// Label holding the originating issue's URL, as GitHub reports it in
/// `html_url`: `https://github.com/<owner>/<repo>/issues/<number>`.
pub const ISSUE_URL_LABEL: &str = "github.issue.url";

/// Label holding the originating issue's title. Only read beside a valid
/// [`ISSUE_URL_LABEL`].
pub const ISSUE_TITLE_LABEL: &str = "github.issue.title";

const GITHUB_URL_PREFIX: &str = "https://github.com/";

/// The GitHub issue a run was started for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceIssue {
    pub repository: GitHubRepositorySlug,
    pub number:     u64,
    pub title:      Option<String>,
}

impl SourceIssue {
    /// Read the issue from a run's labels. A URL that is not exactly a GitHub
    /// issue URL yields `None`.
    #[must_use]
    pub fn from_labels(labels: &HashMap<String, String>) -> Option<Self> {
        let path = labels
            .get(ISSUE_URL_LABEL)?
            .strip_prefix(GITHUB_URL_PREFIX)?;
        let (repository, number) = path.split_once("/issues/")?;
        if !number.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let title = labels
            .get(ISSUE_TITLE_LABEL)
            .map(|title| title.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|title| !title.is_empty());
        Some(Self {
            repository: GitHubRepositorySlug::try_new(repository)?,
            number: number.parse().ok().filter(|number| *number > 0)?,
            title,
        })
    }

    /// The issue's URL, rebuilt from its validated parts.
    #[must_use]
    pub fn url(&self) -> String {
        format!("{}/issues/{}", self.repository.https_url(), self.number)
    }
}

/// The repository and issue a run belongs to, as far as its spec states them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunSource {
    pub repository: Option<GitHubRepositorySlug>,
    pub issue:      Option<SourceIssue>,
}

impl RunSource {
    /// Read the source from a run's spec. The repository is the Git target,
    /// or for a folder run the GitHub origin observed at creation. Origins
    /// outside GitHub are left out, because they can be local paths.
    #[must_use]
    pub fn from_spec(spec: &RunSpec) -> Self {
        let repository = match &spec.target {
            Some(RunTarget::Git(target)) => GitHubRepositorySlug::try_new(&target.repo),
            _ => spec.repo_origin_url().and_then(slug_from_origin),
        };
        Self {
            repository,
            issue: SourceIssue::from_labels(spec.labels()),
        }
    }
}

/// Copy the issue labels of a parent run into a child's, unless the child
/// names an issue of its own.
pub fn inherit_issue_labels(
    labels: &mut HashMap<String, String>,
    parent: &HashMap<String, String>,
) {
    if labels.contains_key(ISSUE_URL_LABEL) || SourceIssue::from_labels(parent).is_none() {
        return;
    }
    labels.remove(ISSUE_TITLE_LABEL);
    for key in [ISSUE_URL_LABEL, ISSUE_TITLE_LABEL] {
        if let Some(value) = parent.get(key) {
            labels.insert(key.to_string(), value.clone());
        }
    }
}

/// The slug of a normalized GitHub origin (`https://github.com/owner/repo`).
fn slug_from_origin(origin: &str) -> Option<GitHubRepositorySlug> {
    let path = origin.strip_prefix(GITHUB_URL_PREFIX)?;
    GitHubRepositorySlug::try_new(path.strip_suffix(".git").unwrap_or(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(entries: &[(&str, &str)]) -> HashMap<String, String> {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect()
    }

    #[test]
    fn issue_is_read_from_its_labels() {
        let issue = SourceIssue::from_labels(&labels(&[
            (ISSUE_URL_LABEL, "https://github.com/acme/widgets/issues/42"),
            (ISSUE_TITLE_LABEL, "  Add export\n validation "),
        ]))
        .unwrap();
        assert_eq!(issue.repository.to_string(), "acme/widgets");
        assert_eq!(issue.number, 42);
        assert_eq!(issue.title.as_deref(), Some("Add export validation"));
        assert_eq!(issue.url(), "https://github.com/acme/widgets/issues/42");
    }

    #[test]
    fn anything_but_a_github_issue_url_is_no_issue() {
        for url in [
            "42",
            "#42",
            "acme/widgets#42",
            "http://github.com/acme/widgets/issues/42",
            "https://github.com.evil.test/acme/widgets/issues/42",
            "https://token@github.com/acme/widgets/issues/42",
            "https://github.com/acme/widgets/pull/42",
            "https://github.com/acme/widgets/issues/",
            "https://github.com/acme/widgets/issues/0",
            "https://github.com/acme/widgets/issues/+42",
            "https://github.com/acme/widgets/issues/42?token=x",
            "https://github.com/acme/widgets/issues/42|x",
        ] {
            assert_eq!(
                SourceIssue::from_labels(&labels(&[(ISSUE_URL_LABEL, url)])),
                None,
                "{url}"
            );
        }
        assert_eq!(
            SourceIssue::from_labels(&labels(&[(ISSUE_TITLE_LABEL, "Only a title")])),
            None
        );
    }

    #[test]
    fn origins_yield_a_slug_only_on_github() {
        assert_eq!(
            slug_from_origin("https://github.com/acme/widgets.git")
                .unwrap()
                .to_string(),
            "acme/widgets"
        );
        for origin in [
            "",
            "/home/someone/widgets",
            "file:///srv/acme/widgets",
            "https://gitlab.com/acme/widgets",
            "https://github.com/acme/widgets/tree/main",
        ] {
            assert_eq!(slug_from_origin(origin), None, "{origin}");
        }
    }

    #[test]
    fn a_child_inherits_the_issue_unless_it_names_one() {
        let parent = labels(&[
            (ISSUE_URL_LABEL, "https://github.com/acme/widgets/issues/42"),
            (ISSUE_TITLE_LABEL, "Parent issue"),
            ("team", "platform"),
        ]);

        let mut child = labels(&[("lane", "checkout")]);
        inherit_issue_labels(&mut child, &parent);
        assert_eq!(child.len(), 3);
        assert_eq!(child[ISSUE_TITLE_LABEL], "Parent issue");
        assert!(!child.contains_key("team"));

        let own = labels(&[(ISSUE_URL_LABEL, "https://github.com/acme/gadgets/issues/7")]);
        let mut child = own.clone();
        inherit_issue_labels(&mut child, &parent);
        assert_eq!(child, own);
    }
}
