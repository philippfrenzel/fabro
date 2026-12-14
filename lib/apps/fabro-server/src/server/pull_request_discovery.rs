//! Finds pull requests that were opened for a run outside Fabro and links
//! them to the run.
//!
//! Fabro links a pull request to a run when it creates the pull request
//! itself (`POST /runs/{id}/pull_request`, or publication at the end of a
//! run). Many workflows open their pull request from inside a stage instead,
//! and runs on a local checkout are often published by hand after the run
//! (push the run branch, `gh pr create`). Neither tells Fabro, so the run
//! list's PR column stayed empty.
//!
//! This sweep closes that gap: every few minutes it takes the recent runs
//! with a github.com origin and no linked pull request, asks GitHub for a
//! pull request whose head is the run branch (`fabro/run/<id>`), and records
//! a `pull_request.linked` record when it finds one. A run that has none yet
//! is asked again later with a growing back-off, so a pull request opened
//! hours after the run is still picked up without polling GitHub hard. A run
//! whose pull request a person unlinked is left alone.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use fabro_store::platform_records::{PlatformRecord, PullRequestLinkedRecord};
use fabro_types::{PullRequestLink, RunId, RunProjection};
use tokio::task::JoinHandle;
use tokio::time::{self, Instant};
use tracing::{Instrument as _, debug, info, info_span, warn};

use super::handler::pull_requests::{load_server_github_credentials, server_github_context};
use super::{AppState, run_records};

/// How often the sweep looks for candidates.
const SCAN_INTERVAL: Duration = Duration::from_mins(2);
/// Runs created longer ago than this are not looked up.
const LOOKBACK: chrono::Duration = chrono::Duration::days(30);
/// At most this many runs per sweep, newest first.
const MAX_CANDIDATES_PER_SCAN: i64 = 200;
/// At most this many GitHub lookups per sweep, so a backlog of runs is
/// worked off over several sweeps instead of in one burst.
const MAX_LOOKUPS_PER_SCAN: usize = 25;
/// Wait after the first lookup that found nothing; doubled after each
/// further miss up to [`MAX_RETRY_DELAY`].
const FIRST_RETRY_DELAY: Duration = Duration::from_mins(5);
const MAX_RETRY_DELAY: Duration = Duration::from_hours(6);

/// When each run that had no pull request yet may be asked about again.
#[derive(Debug, Default)]
pub(super) struct DiscoveryBackoff {
    entries: HashMap<RunId, BackoffEntry>,
}

#[derive(Debug, Clone, Copy)]
struct BackoffEntry {
    misses:     u32,
    next_check: Instant,
}

impl DiscoveryBackoff {
    /// Whether `run_id` may be looked up at `now`.
    pub(super) fn is_due(&self, run_id: &RunId, now: Instant) -> bool {
        self.entries
            .get(run_id)
            .is_none_or(|entry| entry.next_check <= now)
    }

    /// Record a lookup that found nothing (or failed) at `now`.
    pub(super) fn record_miss(&mut self, run_id: RunId, now: Instant) {
        let misses = self
            .entries
            .get(&run_id)
            .map_or(0, |entry| entry.misses)
            .saturating_add(1);
        self.entries.insert(run_id, BackoffEntry {
            misses,
            next_check: now + retry_delay(misses),
        });
    }

    /// Forget a run: linked, or no longer a candidate.
    pub(super) fn forget(&mut self, run_id: &RunId) {
        self.entries.remove(run_id);
    }

    /// Drop every run that is not among `candidates`, so the map stays as
    /// small as the candidate set.
    pub(super) fn retain_candidates(&mut self, candidates: &[RunId]) {
        self.entries.retain(|run_id, _| candidates.contains(run_id));
    }
}

/// The wait after the `misses`-th lookup that found nothing.
fn retry_delay(misses: u32) -> Duration {
    let factor = 2_u32.saturating_pow(misses.saturating_sub(1).min(16));
    FIRST_RETRY_DELAY
        .saturating_mul(factor)
        .min(MAX_RETRY_DELAY)
}

/// Where to look for the run's pull request: GitHub owner, repository and
/// head branch. `None` when the run has a pull request already, has one
/// being created, or has no github.com origin.
pub(super) fn lookup_target(projection: &RunProjection) -> Option<(String, String, String)> {
    if projection.pull_request.is_some()
        || projection
            .pull_request_creation
            .as_ref()
            .is_some_and(fabro_types::PullRequestCreation::is_pending)
    {
        return None;
    }
    let origin = fabro_github::normalize_repo_origin_url(projection.spec.repo_origin_url()?);
    let (owner, repo) = fabro_github::parse_github_owner_repo(&origin).ok()?;
    let head = projection
        .start
        .as_ref()
        .and_then(|start| start.run_branch.clone())
        .unwrap_or_else(|| format!("fabro/run/{}", projection.spec.run_id));
    Some((owner, repo, head))
}

pub(crate) fn spawn_pull_request_discovery(state: Arc<AppState>) -> JoinHandle<()> {
    tokio::spawn(run_discovery(state).instrument(info_span!("pull_request_discovery")))
}

async fn run_discovery(state: Arc<AppState>) {
    let shutdown = state.shutdown_token();
    let mut backoff = DiscoveryBackoff::default();
    let mut interval = time::interval(SCAN_INTERVAL);
    interval.set_missed_tick_behavior(time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            () = shutdown.cancelled() => break,
            _ = interval.tick() => {}
        }
        if let Err(error) = discover_once(&state, &mut backoff).await {
            warn!(%error, "Pull request discovery sweep failed");
        }
    }
}

/// One sweep: look up the due candidates and link what GitHub has.
pub(super) async fn discover_once(
    state: &AppState,
    backoff: &mut DiscoveryBackoff,
) -> anyhow::Result<()> {
    let Ok(creds) = load_server_github_credentials(state).await else {
        debug!("GitHub integration unavailable; skipping pull request discovery");
        return Ok(());
    };
    let Ok(github) = server_github_context(state, &creds) else {
        debug!("GitHub HTTP client unavailable; skipping pull request discovery");
        return Ok(());
    };
    let since_ms = (chrono::Utc::now() - LOOKBACK).timestamp_millis();
    let candidates = state
        .stores
        .run_summaries
        .list_pull_request_discovery_candidate_run_ids(since_ms, MAX_CANDIDATES_PER_SCAN)
        .await?;
    backoff.retain_candidates(&candidates);

    let mut lookups = 0_usize;
    let mut linked = 0_usize;
    for run_id in candidates {
        if lookups >= MAX_LOOKUPS_PER_SCAN || state.shutdown_token().is_cancelled() {
            break;
        }
        if !backoff.is_due(&run_id, Instant::now()) {
            continue;
        }
        let Some(projection) = run_records::projection(state, run_id).await? else {
            backoff.forget(&run_id);
            continue;
        };
        let Some((owner, repo, head)) = lookup_target(&projection) else {
            backoff.forget(&run_id);
            continue;
        };
        lookups += 1;
        match fabro_github::find_pull_request_for_branch(&github, &owner, &repo, &head).await {
            Ok(Some(found)) => {
                if link_found_pull_request(state, run_id, &found.html_url).await? {
                    linked += 1;
                    info!(%run_id, pr_url = %found.html_url, "Linked pull request found for run branch");
                }
                backoff.forget(&run_id);
            }
            Ok(None) => backoff.record_miss(run_id, Instant::now()),
            Err(error) => {
                debug!(%run_id, %owner, %repo, %error, "Pull request lookup failed");
                backoff.record_miss(run_id, Instant::now());
            }
        }
    }
    debug!(lookups, linked, "Pull request discovery sweep finished");
    Ok(())
}

/// Link `html_url` to the run unless a pull request was linked or a
/// creation started while GitHub was asked. Returns whether it linked.
async fn link_found_pull_request(
    state: &AppState,
    run_id: RunId,
    html_url: &str,
) -> anyhow::Result<bool> {
    let link = PullRequestLink::from_github_url(html_url).map_err(anyhow::Error::msg)?;
    let _create_guard = state.pull_request_create_locks.lock(run_id).await;
    let still_unlinked = run_records::projection(state, run_id)
        .await?
        .is_some_and(|projection| lookup_target(&projection).is_some());
    if !still_unlinked {
        return Ok(false);
    }
    run_records::append(
        state,
        run_id,
        PlatformRecord::PullRequestLinked(PullRequestLinkedRecord::from_link(&link)),
    )
    .await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_delay_doubles_from_five_minutes_up_to_six_hours() {
        assert_eq!(retry_delay(1), Duration::from_mins(5));
        assert_eq!(retry_delay(2), Duration::from_mins(10));
        assert_eq!(retry_delay(3), Duration::from_mins(20));
        assert_eq!(
            retry_delay(7),
            Duration::from_hours(5) + Duration::from_mins(20)
        );
        assert_eq!(retry_delay(8), Duration::from_hours(6));
        assert_eq!(retry_delay(u32::MAX), Duration::from_hours(6));
    }

    #[test]
    fn backoff_holds_a_run_until_its_next_check() {
        let mut backoff = DiscoveryBackoff::default();
        let run_id = RunId::new();
        let now = Instant::now();
        assert!(backoff.is_due(&run_id, now));

        backoff.record_miss(run_id, now);
        assert!(!backoff.is_due(&run_id, now + Duration::from_mins(4)));
        assert!(backoff.is_due(&run_id, now + Duration::from_mins(5)));

        backoff.record_miss(run_id, now);
        assert!(!backoff.is_due(&run_id, now + Duration::from_mins(9)));

        backoff.forget(&run_id);
        assert!(backoff.is_due(&run_id, now));
    }

    #[test]
    fn backoff_drops_runs_that_are_no_longer_candidates() {
        let mut backoff = DiscoveryBackoff::default();
        let kept = RunId::new();
        let dropped = RunId::new();
        let now = Instant::now();
        backoff.record_miss(kept, now);
        backoff.record_miss(dropped, now);

        backoff.retain_candidates(&[kept]);

        assert!(!backoff.is_due(&kept, now));
        assert!(backoff.is_due(&dropped, now));
    }
}
