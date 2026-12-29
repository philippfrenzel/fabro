//! Bringing a view an earlier fold wrote up to date.
//!
//! A stored view is the fold of the items the run's stream holds, and a
//! pass only folds items past the view's positions. When the fold learns to
//! read something it used to skip (ACP envelopes and metrics, fold version
//! 1), the views already stored lack it, and a finished run never gets
//! another item to fold. Such a view names no fold version
//! (`FoldState::fold_version` reads as zero), and its next pass refreshes
//! it here before anything else:
//!
//! - The items are the ones the view already folded, read back from
//!   `petri_stream` in delivery order up to the view's own head. They are
//!   folded from scratch by the current fold, and the stored view takes from
//!   the result only what the new fold derives (`RunView::adopt_acp`).
//!   Everything else in it, the fold's bookkeeping and the run's control state
//!   included, stays as it was written.
//! - Nothing is added to the stream and no position moves, so event ids,
//!   delivery sequences and readers' cursors are what they were. The items past
//!   the view's head are the ordinary pass's, which runs next.
//! - The refreshed view is written in one transaction that first checks the
//!   stored positions and head are still the ones the refresh read, so it never
//!   replaces a view another projector moved on.
//! - A stream that does not read back whole (a missing or undecodable row)
//!   leaves the view as it is, unmarked: it is served as before, and a later
//!   projector may try again.
//!
//! This is a lazy, state-driven rewrite of derived data in the normal write
//! path, not a migration: the records are untouched and the refresh is
//! idempotent.

use fabro_db::LockScope;
use fabro_store::RunSummaryStore;
use fabro_store::platform_records::{StoredPlatformRecord, now_ms};
use fabro_types::RunId;
use petri_execution::events::RunEvent;
use tracing::{debug, info, warn};

use super::cache::RunCache;
use super::{Positions, ProjectError, Projector, stream};
use crate::projection::{FOLD_VERSION, Item, RunView};

/// Why a run's stored stream could not be folded again.
#[derive(Debug, thiserror::Error)]
enum Unreadable {
    #[error("the stream holds {found} of the view's {expected} items")]
    Missing { expected: u64, found: usize },
    #[error("the stream has no item at delivery sequence {0}")]
    Gap(u64),
    #[error("the item at delivery sequence {seq} does not decode")]
    Decode {
        seq:    u64,
        #[source]
        source: serde_json::Error,
    },
}

impl Projector {
    /// Bring the cache's view up to the current fold if an earlier fold
    /// wrote it. `false` when the stored view moved under the refresh (the
    /// cache no longer describes it and the pass must start over); `true`
    /// otherwise, whether or not there was anything to do.
    pub(super) async fn refresh_view(
        &self,
        run_id: RunId,
        run: &mut RunCache,
    ) -> Result<bool, ProjectError> {
        if run.view.view.state.fold_version >= FOLD_VERSION || run.refresh_held {
            return Ok(true);
        }
        let head = run.view.stream_seq;
        if head == 0 {
            // Nothing was folded yet, so no earlier fold left its mark.
            run.view.view.state.fold_version = FOLD_VERSION;
            return Ok(true);
        }
        let mut view = run.view.view.clone();
        let mut gained = false;
        if self.stream_mentions_acp(run_id, head).await? {
            match self.refold(run_id, head).await? {
                Ok(refolded) => {
                    view.adopt_acp(&refolded);
                    gained = true;
                }
                Err(reason) => {
                    warn!(
                        run_id = %run_id,
                        reason = %reason,
                        "the run's stored stream does not read back; its view keeps what an \
                         earlier fold wrote"
                    );
                    run.refresh_held = true;
                    return Ok(true);
                }
            }
        }
        view.state.fold_version = FOLD_VERSION;
        if !self
            .write_refreshed(run_id, &view, &run.view.positions, head)
            .await?
        {
            return Ok(false);
        }
        if gained {
            info!(run_id = %run_id, "Petri projection refreshed from its stored stream");
        } else {
            debug!(run_id = %run_id, "Petri projection marked current; nothing to refresh");
        }
        run.view.view = view;
        Ok(true)
    }

    /// Whether any item the view folded could carry something the ACP fold
    /// reads: an `acp` progress envelope or an `acp.*` metric. A cheap
    /// screen, so the many runs no ACP agent took part in are not folded
    /// again; a false positive costs only that fold.
    async fn stream_mentions_acp(&self, run_id: RunId, head: u64) -> Result<bool, ProjectError> {
        let found = self
            .views
            .query(
                "SELECT stream_seq FROM petri_stream WHERE run_id = $1 AND stream_seq <= $2 AND \
                 item_kind = 'petri' AND event_json LIKE '%\"acp%' LIMIT 1",
            )
            .bind(run_id.to_string())
            .bind(stream::column(head))
            .fetch_optional()
            .await?;
        Ok(found.is_some())
    }

    /// The view the current fold gives over the items the stored view
    /// already folded: the stream's rows up to `head`, in delivery order.
    async fn refold(
        &self,
        run_id: RunId,
        head: u64,
    ) -> Result<Result<RunView, Unreadable>, ProjectError> {
        let rows = self
            .views
            .query(
                "SELECT stream_seq, item_kind, event_json FROM petri_stream WHERE run_id = $1 AND \
                 stream_seq <= $2 ORDER BY stream_seq",
            )
            .bind(run_id.to_string())
            .bind(stream::column(head))
            .fetch_all()
            .await?;
        if u64::try_from(rows.len()).unwrap_or(u64::MAX) != head {
            return Ok(Err(Unreadable::Missing {
                expected: head,
                found:    rows.len(),
            }));
        }
        let mut view = RunView::new();
        for (expected, row) in (1..=head).zip(&rows) {
            let stream_seq: i64 = row.try_get("stream_seq")?;
            let item_kind: String = row.try_get("item_kind")?;
            let event_json: String = row.try_get("event_json")?;
            if u64::try_from(stream_seq).unwrap_or(0) != expected {
                return Ok(Err(Unreadable::Gap(expected)));
            }
            let undecodable = |source| Unreadable::Decode {
                seq: expected,
                source,
            };
            if item_kind == "platform" {
                match serde_json::from_str::<StoredPlatformRecord>(&event_json) {
                    Ok(record) => view.fold(&Item::Platform(&record), expected),
                    Err(source) => return Ok(Err(undecodable(source))),
                }
            } else {
                match serde_json::from_str::<RunEvent>(&event_json) {
                    Ok(event) => view.fold(&Item::Petri(&event), expected),
                    Err(source) => return Ok(Err(undecodable(source))),
                }
            }
        }
        Ok(Ok(view))
    }

    /// Store the refreshed view over the one it was read from: the
    /// projection and the fold state only, at the same positions and head.
    /// `false`, with nothing written, when the stored row is no longer the
    /// one the refresh read. The `runs` row follows the projection unless a
    /// platform record the view has not folded is already committed: that
    /// record wrote the row itself, and the pass that folds it writes it
    /// next.
    async fn write_refreshed(
        &self,
        run_id: RunId,
        view: &RunView,
        positions: &Positions,
        stream_seq: u64,
    ) -> Result<bool, ProjectError> {
        let id = run_id.to_string();
        let mut tx = self.views.begin_write().await?;
        // An append to the run's platform records and every other view
        // transaction take the same lock, so what is checked here holds
        // until the commit.
        fabro_db::lock_scope(&mut tx, LockScope::Run(&id)).await?;
        let stored = tx
            .query("SELECT positions_json, stream_seq FROM petri_projection WHERE run_id = $1")
            .bind(&id)
            .fetch_optional()
            .await?;
        let unmoved = match stored {
            Some(row) => {
                let positions_json: String = row.try_get("positions_json")?;
                let stored_seq: i64 = row.try_get("stream_seq")?;
                let stored_positions: Positions =
                    serde_json::from_str(&positions_json).map_err(ProjectError::Encode)?;
                u64::try_from(stored_seq).unwrap_or(0) == stream_seq
                    && stored_positions.platform_seq == positions.platform_seq
                    && stored_positions.held() == positions.held()
            }
            None => false,
        };
        if !unmoved {
            // Dropping the transaction would close its connection.
            tx.rollback().await?;
            return Ok(false);
        }
        let projection_json =
            serde_json::to_string(&view.projection).map_err(ProjectError::Encode)?;
        let fold_json = serde_json::to_string(&view.state).map_err(ProjectError::Encode)?;
        tx.query(
            "UPDATE petri_projection SET projection_json = $1, fold_json = $2, updated_at_ms = $3 \
             WHERE run_id = $4",
        )
        .bind(projection_json)
        .bind(fold_json)
        .bind(stream::column(now_ms()))
        .bind(&id)
        .execute()
        .await?;
        let platform_head: i64 = tx
            .query("SELECT COALESCE(MAX(seq), 0) AS head FROM platform_records WHERE run_id = $1")
            .bind(&id)
            .fetch_one()
            .await?
            .try_get("head")?;
        if u64::try_from(platform_head).unwrap_or(0) == positions.platform_seq
            && let Some(projection) = view.projection.as_ref()
        {
            RunSummaryStore::write_petri_run_row(&mut tx, &run_id, projection)
                .await
                .map_err(ProjectError::Store)?;
        }
        tx.commit().await?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use fabro_db::DbPool;
    use fabro_db::test_support::TestDatabase;
    use fabro_store::platform_records::{
        PlatformRecord, PlatformRecordStore, RunCreatedRecord, RunLifecycleKind, RunLifecycleRecord,
    };
    use fabro_store::test_support;
    use fabro_types::{RunStatus, test_support as types_support};
    use lithos_llm::types::{Cost, CostSource, Usage};
    use petri_execution::events::{Derived, ViewEvent};
    use petri_runtime::ir::Status;
    use serde_json::{Value, json};
    use sqly::Database;

    use super::*;
    use crate::projection::acp::tests::{
        acp_event, acp_outcome, chunk, plan, step_finished, step_started, tokens, tool,
        usage_update,
    };
    use crate::projector::stored_positions;

    const STAGE: (u64, u64) = (1, 4);

    /// The derived event that makes a firing a stage.
    fn visit_started(stage: (u64, u64), recorded_at: u64) -> RunEvent {
        let mut event = step_started(stage, 1, recorded_at);
        event.id.index = 1;
        event.record = None;
        event.derived = Some(Derived::View(ViewEvent::VisitStarted {
            inputs: Vec::new(),
        }));
        event
    }

    /// One finished ACP attempt: a thought, a message around a tool call, a
    /// plan, live cost and context, and the terminal metrics.
    fn acp_attempt() -> Vec<RunEvent> {
        let reported = Usage {
            tokens: tokens(),
            cost:   Some(Cost {
                usd_micros: 900_000,
                source:     CostSource::Provider,
            }),
        };
        vec![
            visit_started(STAGE, 2_000),
            step_started(STAGE, 1, 2_500),
            acp_event(STAGE, 1, 3_000, &chunk("s", 1, "agent_thought_chunk", "hm")),
            acp_event(
                STAGE,
                1,
                3_001,
                &chunk("s", 2, "agent_message_chunk", "I will "),
            ),
            acp_event(
                STAGE,
                1,
                3_002,
                &tool(
                    "s",
                    3,
                    &json!({
                        "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run tests",
                        "status": "completed",
                    }),
                ),
            ),
            acp_event(STAGE, 1, 3_003, &plan(4, &json!([{ "content": "Read" }]))),
            acp_event(
                STAGE,
                1,
                3_004,
                &usage_update(
                    5,
                    &json!({
                        "used": 1_500, "size": 200_000,
                        "cost": { "amount": 0.25, "currency": "USD" },
                    }),
                ),
            ),
            acp_event(
                STAGE,
                1,
                3_005,
                &chunk("s", 6, "agent_message_chunk", "done."),
            ),
            step_finished(STAGE, 1, 3_500, acp_outcome(Status::Success, 3, &reported)),
        ]
    }

    /// A run that never met an ACP agent.
    fn plain_attempt() -> Vec<RunEvent> {
        vec![visit_started(STAGE, 2_000), step_started(STAGE, 1, 2_500)]
    }

    struct Seeded {
        /// The pool Petri's records would be in; this run has none.
        records:   DbPool,
        views:     TestDatabase,
        projector: Arc<Projector>,
        run_id:    RunId,
        /// The view the current fold gives over the run's items.
        fresh:     RunView,
    }

    /// A run whose `run.created` record and `events` are folded and stored
    /// as a caught-up view with its stream, and no Petri record to read.
    async fn seed(events: &[RunEvent]) -> Seeded {
        let records_pool = test_support::in_memory_pool_with(&[
            fabro_db::BLOBS_MIGRATION_SQL,
            fabro_db::PETRI_RECORDS_MIGRATION_SQL,
        ]);
        let views = TestDatabase::new().await;
        let run_id = RunId::new();
        let mut spec = types_support::test_run_spec();
        spec.run_id = run_id;
        let platform = PlatformRecordStore::new((*views).clone());
        platform
            .append(
                &run_id,
                &PlatformRecord::RunCreated(RunCreatedRecord {
                    spec,
                    title: Some("A run".to_string()),
                    parent_id: None,
                    retried_from: None,
                    web_url: None,
                }),
                None,
            )
            .await
            .expect("the created record stores");
        let records = platform.read(&run_id).await.expect("the records read");
        let mut items: Vec<Item<'_>> = records.iter().map(Item::Platform).collect();
        items.extend(events.iter().map(Item::Petri));
        let mut fresh = RunView::new();
        let mut positions = Positions::default();
        let mut stream_seq = 0;
        let rows = stream::stream_rows(&items, &mut fresh, &mut positions, &mut stream_seq)
            .expect("the items fold");
        let projector = Projector::new(records_pool.clone(), (*views).clone());
        let written = projector
            .write_view(
                run_id,
                &fresh,
                &positions,
                stream_seq,
                &rows,
                positions.platform_seq,
            )
            .await
            .expect("the view writes");
        assert!(written);
        Seeded {
            records: records_pool,
            views,
            projector,
            run_id,
            fresh,
        }
    }

    /// The stored projection and fold state, as JSON.
    async fn stored(views: &Database, run_id: RunId) -> (Value, Value) {
        let row = views
            .query("SELECT projection_json, fold_json FROM petri_projection WHERE run_id = $1")
            .bind(run_id.to_string())
            .fetch_one()
            .await
            .expect("the view is stored");
        let projection: String = row.try_get("projection_json").expect("a projection");
        let fold: String = row.try_get("fold_json").expect("a fold state");
        (
            serde_json::from_str(&projection).expect("the projection is JSON"),
            serde_json::from_str(&fold).expect("the fold state is JSON"),
        )
    }

    fn strip_acp(value: &mut Value) {
        match value {
            Value::Object(fields) => {
                if fields.contains_key("first_event_seq") {
                    fields.remove("acp");
                    fields.remove("usage_by_model");
                    fields.insert("usage".to_string(), json!(Usage::default()));
                }
                fields.values_mut().for_each(strip_acp);
            }
            Value::Array(items) => items.iter_mut().for_each(strip_acp),
            _ => {}
        }
    }

    /// Rewrite the stored view as the fold before ACP wrote it: no ACP
    /// projection or reported usage on any stage, no ACP bookkeeping and no
    /// fold version. The stream and the positions are what they were.
    async fn age(views: &Database, run_id: RunId) -> (Value, Value) {
        let (mut projection, mut fold) = stored(views, run_id).await;
        strip_acp(&mut projection);
        let state = fold.as_object_mut().expect("the fold state is an object");
        state.remove("acp");
        state.remove("fold_version");
        views.query(
            "UPDATE petri_projection SET projection_json = $1, fold_json = $2 WHERE run_id = $3",
        )
        .bind(projection.to_string())
        .bind(fold.to_string())
        .bind(run_id.to_string())
        .execute()
        .await
        .expect("the old view stores");
        (projection, fold)
    }

    async fn stream_rows_of(views: &Database, run_id: RunId) -> Vec<(i64, String, String, String)> {
        views
            .query(
                "SELECT stream_seq, item_kind, item_id, event_json FROM petri_stream WHERE \
                 run_id = $1 ORDER BY stream_seq",
            )
            .bind(run_id.to_string())
            .fetch_all()
            .await
            .expect("the stream reads")
            .iter()
            .map(|row| {
                let text = |column| row.try_get::<String>(column).expect("a text column");
                (
                    row.try_get("stream_seq").expect("a sequence"),
                    text("item_kind"),
                    text("item_id"),
                    text("event_json"),
                )
            })
            .collect()
    }

    fn json_of<T: serde::Serialize>(value: &T) -> Value {
        serde_json::to_value(value).expect("the value encodes")
    }

    /// A finished, caught-up view an earlier fold wrote gains the ACP
    /// evidence its stream holds without a new record: it equals the fresh
    /// fold, and its stream, positions and head are untouched. Doing it
    /// again changes nothing.
    #[tokio::test]
    async fn a_caught_up_old_view_gains_its_acp_evidence() {
        let seeded = seed(&acp_attempt()).await;
        let (views, run_id) = (&*seeded.views, seeded.run_id);
        let stream_before = stream_rows_of(views, run_id).await;
        let positions_before = stored_positions(views, run_id).await.expect("positions");
        let (old_projection, _) = age(views, run_id).await;
        assert_ne!(old_projection, json_of(&seeded.fresh.projection));

        // A projector that starts on the old view, as after an upgrade.
        let upgraded = Projector::new(seeded.records.clone(), views.clone());
        let report = upgraded.project_run(run_id).await.expect("the pass runs");

        assert!(report.skipped, "nothing new was folded");
        let (projection, fold) = stored(views, run_id).await;
        assert_eq!(projection, json_of(&seeded.fresh.projection));
        assert_eq!(fold, json_of(&seeded.fresh.state));
        assert_eq!(fold["fold_version"], json!(FOLD_VERSION));
        assert_eq!(stream_rows_of(views, run_id).await, stream_before);
        assert_eq!(
            stored_positions(views, run_id).await.expect("positions"),
            positions_before
        );

        let again = Projector::new(seeded.records.clone(), views.clone());
        assert!(
            again
                .project_run(run_id)
                .await
                .expect("a second pass")
                .skipped
        );
        assert_eq!(stored(views, run_id).await, (projection, fold));
        // The seeding projector's cache describes the same positions; its
        // next pass is a no-op too.
        assert!(
            seeded
                .projector
                .project_run(run_id)
                .await
                .expect("a pass")
                .skipped
        );
    }

    /// A view of a run no ACP agent took part in is marked current and
    /// otherwise left exactly as it was.
    #[tokio::test]
    async fn an_old_view_without_acp_records_is_only_marked() {
        let seeded = seed(&plain_attempt()).await;
        let (views, run_id) = (&*seeded.views, seeded.run_id);
        let (old_projection, mut old_fold) = age(views, run_id).await;

        let upgraded = Projector::new(seeded.records.clone(), views.clone());
        upgraded.project_run(run_id).await.expect("the pass runs");

        let (projection, fold) = stored(views, run_id).await;
        assert_eq!(projection, old_projection);
        old_fold["fold_version"] = json!(FOLD_VERSION);
        assert_eq!(fold, old_fold);
    }

    /// A stream that does not read back whole leaves the old view served
    /// as it was and unmarked, however often the pass runs; once the stream
    /// reads again, a later projector refreshes the view.
    #[tokio::test]
    async fn an_unreadable_stream_leaves_the_old_view_unmarked() {
        let seeded = seed(&acp_attempt()).await;
        let (views, run_id) = (&*seeded.views, seeded.run_id);
        let old = age(views, run_id).await;
        let rows = stream_rows_of(views, run_id).await;
        let garble = |event_json: String| async move {
            views
                .query(
                    "UPDATE petri_stream SET event_json = $1 WHERE run_id = $2 AND stream_seq = 5",
                )
                .bind(event_json)
                .bind(run_id.to_string())
                .execute()
                .await
                .expect("the row updates");
        };

        // The table only holds JSON; this is JSON that is no event.
        garble(json!({ "was": "acp" }).to_string()).await;
        let upgraded = Projector::new(seeded.records.clone(), views.clone());
        for _ in 0..2 {
            upgraded.project_run(run_id).await.expect("the pass runs");
            assert_eq!(stored(views, run_id).await, old);
        }

        views
            .query("DELETE FROM petri_stream WHERE run_id = $1 AND stream_seq = 5")
            .bind(run_id.to_string())
            .execute()
            .await
            .expect("the row deletes");
        let restarted = Projector::new(seeded.records.clone(), views.clone());
        restarted.project_run(run_id).await.expect("the pass runs");
        assert_eq!(
            stored(views, run_id).await,
            old,
            "a missing item is not recovered"
        );

        let (seq, kind, id, event_json) = rows[4].clone();
        views
            .query(
                "INSERT INTO petri_stream (run_id, stream_seq, item_kind, item_id, event_json) \
             VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(run_id.to_string())
            .bind(seq)
            .bind(kind)
            .bind(id)
            .bind(event_json)
            .execute()
            .await
            .expect("the row is restored");
        let later = Projector::new(seeded.records.clone(), views.clone());
        later.project_run(run_id).await.expect("the pass runs");
        let (projection, _) = stored(views, run_id).await;
        assert_eq!(projection, json_of(&seeded.fresh.projection));
    }

    /// An old view with a record still to fold is refreshed and then folds
    /// it: the result is the fresh fold of everything, and only the new
    /// item joins the stream.
    #[tokio::test]
    async fn an_active_old_view_folds_its_next_record_like_a_fresh_one() {
        let seeded = seed(&acp_attempt()).await;
        let (views, run_id) = (&*seeded.views, seeded.run_id);
        let stream_before = stream_rows_of(views, run_id).await;
        age(views, run_id).await;
        let platform = PlatformRecordStore::new(views.clone());
        platform
            .append(
                &run_id,
                &PlatformRecord::RunLifecycle(
                    RunLifecycleRecord::new(RunLifecycleKind::Runnable)
                        .with_status(RunStatus::Runnable),
                ),
                None,
            )
            .await
            .expect("the lifecycle record stores");
        let records = platform.read(&run_id).await.expect("the records read");
        let mut expected = seeded.fresh.clone();
        let next = u64::try_from(stream_before.len()).expect("a count") + 1;
        expected.fold(&Item::Platform(&records[1]), next);

        let upgraded = Projector::new(seeded.records.clone(), views.clone());
        let report = upgraded.project_run(run_id).await.expect("the pass runs");

        assert!(!report.skipped);
        assert_eq!((report.platform_records, report.stream_seq), (1, next));
        let (projection, fold) = stored(views, run_id).await;
        assert_eq!(projection, json_of(&expected.projection));
        assert_eq!(fold["acp"], json_of(&expected.state.acp));
        let stream = stream_rows_of(views, run_id).await;
        assert_eq!(stream[..stream_before.len()], stream_before[..]);
        assert_eq!(stream.len(), stream_before.len() + 1);
    }

    /// A refresh computed over a view that has since moved writes nothing.
    #[tokio::test]
    async fn a_refresh_never_replaces_a_view_that_moved() {
        let seeded = seed(&acp_attempt()).await;
        let (views, run_id) = (&*seeded.views, seeded.run_id);
        let old = age(views, run_id).await;
        let (positions, stream_seq) = stored_positions(views, run_id)
            .await
            .expect("positions")
            .expect("the view is stored");

        let behind = seeded
            .projector
            .write_refreshed(run_id, &seeded.fresh, &positions, stream_seq - 1)
            .await
            .expect("the transaction runs");
        assert!(!behind);
        let mut elsewhere = positions.clone();
        elsewhere.platform_seq += 1;
        let moved = seeded
            .projector
            .write_refreshed(run_id, &seeded.fresh, &elsewhere, stream_seq)
            .await
            .expect("the transaction runs");
        assert!(!moved);
        assert_eq!(stored(views, run_id).await, old);
    }

    /// The refreshed view carries the fold's ACP bookkeeping, so the
    /// attempt's next envelopes fold as on a view that never was old: a
    /// redelivered one is dropped and the open text group continues.
    #[test]
    fn a_refreshed_view_continues_the_attempt_it_was_in() {
        let mut events = acp_attempt();
        events.pop();
        let mut fresh = RunView::new();
        let created = seed_created();
        fresh.fold(&Item::Platform(&created), 1);
        for (index, event) in events.iter().enumerate() {
            fresh.fold(&Item::Petri(event), index as u64 + 2);
        }
        let mut old = fresh.clone();
        old.state.acp.clear();
        old.state.fold_version = 0;
        let mut projection = json_of(&old.projection);
        strip_acp(&mut projection);
        old.projection = serde_json::from_value(projection).expect("the projection decodes");

        old.adopt_acp(&fresh);
        let more = [
            acp_event(
                STAGE,
                1,
                3_005,
                &chunk("s", 6, "agent_message_chunk", "done."),
            ),
            acp_event(
                STAGE,
                1,
                3_006,
                &chunk("s", 7, "agent_message_chunk", " Bye."),
            ),
        ];
        for event in &more {
            old.fold(&Item::Petri(event), 99);
            fresh.fold(&Item::Petri(event), 99);
        }

        assert_eq!(json_of(&old.projection), json_of(&fresh.projection));
        assert_eq!(old.state.acp, fresh.state.acp);
    }

    fn seed_created() -> StoredPlatformRecord {
        StoredPlatformRecord {
            seq:         1,
            recorded_at: 1_000,
            record:      PlatformRecord::RunCreated(RunCreatedRecord {
                spec:         types_support::test_run_spec(),
                title:        Some("A run".to_string()),
                parent_id:    None,
                retried_from: None,
                web_url:      None,
            }),
            position:    None,
        }
    }
}
