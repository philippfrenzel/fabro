//! Finding the pull request a branch was opened from.
//!
//! A run's work lands on its run branch (`fabro/run/<id>`). Workflows often
//! open the pull request themselves (a stage that calls the GitHub API), or a
//! person opens it by hand after the run; neither path tells Fabro. This
//! lookup lets the server find such a pull request afterwards by the branch
//! it was opened from.

use anyhow::{Context as _, bail};
use fabro_redact::DisplaySafeUrl;
use serde::Deserialize;

use crate::{GitHubContext, HttpClient, HttpMethod, github_headers};

/// A pull request found for a head branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchPullRequest {
    pub number:   u64,
    pub html_url: String,
    /// `open` or `closed` (a merged pull request is `closed`).
    pub state:    String,
}

/// Find the pull request opened from `owner:head` in `owner/repo`, open or
/// closed. When the branch has several, an open one wins over a closed one,
/// and the newest (highest number) wins among equals. `Ok(None)` when the
/// branch has none.
pub async fn find_pull_request_for_branch(
    ctx: &GitHubContext<'_>,
    owner: &str,
    repo: &str,
    head: &str,
) -> anyhow::Result<Option<BranchPullRequest>> {
    let client = ctx.http_client()?;
    find_pull_request_for_branch_with_client(&client, ctx, owner, repo, head).await
}

/// [`find_pull_request_for_branch`] over an explicit HTTP client, for tests.
pub async fn find_pull_request_for_branch_with_client(
    client: &impl HttpClient,
    ctx: &GitHubContext<'_>,
    owner: &str,
    repo: &str,
    head: &str,
) -> anyhow::Result<Option<BranchPullRequest>> {
    #[derive(Deserialize)]
    struct PullRequestListItem {
        html_url: String,
        number:   u64,
        state:    String,
    }

    let token = ctx
        .creds
        .resolve_bearer_token(
            client,
            owner,
            repo,
            ctx.base_url,
            serde_json::json!({ "pull_requests": "read" }),
        )
        .await?;
    let mut url = DisplaySafeUrl::parse(&format!("{}/repos/{owner}/{repo}/pulls", ctx.base_url))
        .context("Failed to build pull request lookup URL")?;
    url.query_pairs_mut()
        .append_pair("state", "all")
        .append_pair("head", &format!("{owner}:{head}"))
        .append_pair("per_page", "20");
    let auth = format!("Bearer {token}");
    let resp = client
        .request(
            HttpMethod::Get,
            &url.raw_string(),
            &github_headers(&auth),
            None,
        )
        .await
        .context("Failed to look up pull requests for branch")?;
    if resp.status != 200 {
        bail!(
            "Unexpected status {} looking up pull requests for branch {head}: {}",
            resp.status,
            resp.text()
        );
    }

    let pull_requests = resp
        .json::<Vec<PullRequestListItem>>()
        .context("Failed to parse pull request lookup response")?;
    Ok(pull_requests
        .into_iter()
        .max_by_key(|pr| (pr.state == "open", pr.number))
        .map(|pr| BranchPullRequest {
            number:   pr.number,
            html_url: pr.html_url,
            state:    pr.state,
        }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GitHubCredentials;
    use crate::tests_mock::MockHttpClient;

    const LOOKUP_PATH: &str =
        "/repos/owner/repo/pulls?state=all&head=owner%3Afabro%2Frun%2F1&per_page=20";

    async fn lookup(body: &str) -> Option<BranchPullRequest> {
        let mock = MockHttpClient::new()
            .on(HttpMethod::Get, LOOKUP_PATH, 200, body)
            .with_req_header("Authorization", "Bearer ghu_test");
        let creds = GitHubCredentials::Pat("ghu_test".to_string());
        let ctx = GitHubContext::new(&creds, "https://api.test");
        find_pull_request_for_branch_with_client(&mock, &ctx, "owner", "repo", "fabro/run/1")
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn prefers_the_open_pull_request_over_newer_closed_ones() {
        let found = lookup(
            r#"[
                {"html_url": "https://github.com/owner/repo/pull/19", "number": 19, "state": "closed"},
                {"html_url": "https://github.com/owner/repo/pull/18", "number": 18, "state": "open"}
            ]"#,
        )
        .await
        .expect("a pull request should be found");
        assert_eq!(found.number, 18);
        assert_eq!(found.state, "open");
    }

    #[tokio::test]
    async fn takes_the_newest_when_all_are_closed() {
        let found = lookup(
            r#"[
                {"html_url": "https://github.com/owner/repo/pull/17", "number": 17, "state": "closed"},
                {"html_url": "https://github.com/owner/repo/pull/21", "number": 21, "state": "closed"}
            ]"#,
        )
        .await
        .expect("a pull request should be found");
        assert_eq!(found.number, 21);
        assert_eq!(found.html_url, "https://github.com/owner/repo/pull/21");
    }

    #[tokio::test]
    async fn returns_none_when_the_branch_has_no_pull_request() {
        assert_eq!(lookup("[]").await, None);
    }
}
