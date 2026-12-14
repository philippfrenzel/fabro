//! Cost insights: what finished runs of a workflow cost, by size and stage.
//!
//! A run's size is the run summary's `size` (XS..XL), the bucket Fabro
//! puts the run's cost in. A group's figures are a forecast within that
//! bucket: when you expect a new run of a workflow to be, say, an `M`, it
//! is expected to cost about the group's median, and rarely more than its
//! 80th percentile, and the stage breakdown shows where that cost goes.
//!
//! The aggregation is pure: the handler turns each run into a
//! [`RunCostSample`] and [`aggregate`] folds the samples into groups.

use std::collections::{BTreeMap, HashMap};

use fabro_api::types::{CostInsightGroup, CostInsightStage, CostInsights, CostStatistics};
use fabro_types::usage_rollup::ProjectionUsageRollup;
use fabro_types::{Run, RunProjection};
use lithos_llm::types::{TokenCounts, Usage};

/// The sizes in their natural order; other values sort after them.
const SIZE_ORDER: [&str; 5] = ["XS", "S", "M", "L", "XL"];

/// One finished run, reduced to what the insights need.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RunCostSample {
    pub workflow_slug: Option<String>,
    pub workflow_name: String,
    /// The run's size bucket, as `XS`..`XL`.
    pub size:          Option<String>,
    /// Tokens and cost summed over every stage visit.
    pub usage:         Usage,
    /// The run's clock duration, when known.
    pub wall_time_ms:  Option<u64>,
    /// The nodes that used tokens or carried a cost, in the order they first
    /// ran.
    pub stages:        Vec<StageCostSample>,
}

/// One workflow node's usage within a run, summed over its visits.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StageCostSample {
    pub node_id: String,
    pub visits:  u32,
    pub usage:   Usage,
    /// The model of the node's latest usage-bearing visit, as `provider:model`.
    pub model:   Option<String>,
}

impl RunCostSample {
    /// Reduce a finished run's summary and projection to a sample.
    pub(crate) fn from_run(
        run: &Run,
        projection: &RunProjection,
        rollup: &ProjectionUsageRollup,
    ) -> Self {
        let workflow_name = run
            .workflow
            .name
            .clone()
            .or_else(|| run.workflow.slug.clone())
            .unwrap_or_else(|| projection.spec().graph().name.clone());
        let stages = rollup
            .stages
            .iter()
            .filter(|stage| !fabro_types::usage_is_empty(&stage.usage))
            .map(|stage| StageCostSample {
                node_id: stage.node_id.clone(),
                visits:  u32::try_from(projection.list_node_visits(&stage.node_id).len())
                    .unwrap_or(u32::MAX)
                    .max(1),
                usage:   stage.usage,
                model:   stage
                    .model
                    .as_ref()
                    .map(|model| format!("{}:{}", model.provider, model.model_id)),
            })
            .collect();
        Self {
            workflow_slug: run.workflow.slug.clone(),
            workflow_name,
            size: Some(run.size.to_string()),
            usage: rollup.totals,
            wall_time_ms: run.timing.map(|timing| timing.wall_time_ms),
            stages,
        }
    }
}

/// Fold the samples into one group per workflow and size.
pub(crate) fn aggregate(samples: &[RunCostSample]) -> CostInsights {
    let mut groups: BTreeMap<GroupKey, Vec<&RunCostSample>> = BTreeMap::new();
    for sample in samples {
        groups.entry(GroupKey::of(sample)).or_default().push(sample);
    }
    CostInsights {
        runs_considered: samples.len() as u64,
        groups:          groups.into_values().map(|runs| group(&runs)).collect(),
    }
}

/// Sort key: workflow name, then size in XS..XL order, other sizes by
/// name, runs without a size last.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct GroupKey {
    workflow_name: String,
    workflow_slug: Option<String>,
    size_rank:     usize,
    size:          Option<String>,
}

impl GroupKey {
    fn of(sample: &RunCostSample) -> Self {
        let size_rank = match &sample.size {
            Some(size) => SIZE_ORDER
                .iter()
                .position(|known| known == size)
                .unwrap_or(SIZE_ORDER.len()),
            None => SIZE_ORDER.len() + 1,
        };
        Self {
            workflow_name: sample.workflow_name.clone(),
            workflow_slug: sample.workflow_slug.clone(),
            size_rank,
            size: sample.size.clone(),
        }
    }
}

fn group(runs: &[&RunCostSample]) -> CostInsightGroup {
    let first = runs[0];
    let run_costs = runs
        .iter()
        .filter_map(|run| priced_cost(&run.usage))
        .collect::<Vec<_>>();
    let mut wall_times = runs
        .iter()
        .filter_map(|run| run.wall_time_ms)
        .collect::<Vec<_>>();
    wall_times.sort_unstable();
    CostInsightGroup {
        workflow_slug:       first.workflow_slug.clone(),
        workflow_name:       first.workflow_name.clone(),
        size:                first.size.clone(),
        runs:                runs.len() as u64,
        priced_runs:         run_costs.len() as u64,
        cost:                cost_statistics(run_costs),
        mean_tokens:         mean_tokens(runs.iter().map(|run| run.usage.tokens)),
        median_wall_time_ms: nearest_rank(&wall_times, 50),
        stages:              stages(runs),
    }
}

fn stages(runs: &[&RunCostSample]) -> Vec<CostInsightStage> {
    let mut order = Vec::<&str>::new();
    let mut by_node = HashMap::<&str, Vec<&StageCostSample>>::new();
    for run in runs {
        for stage in &run.stages {
            let entry = by_node.entry(stage.node_id.as_str()).or_default();
            if entry.is_empty() {
                order.push(stage.node_id.as_str());
            }
            entry.push(stage);
        }
    }
    order
        .into_iter()
        .map(|node_id| {
            let samples = &by_node[node_id];
            let visits: u64 = samples.iter().map(|stage| u64::from(stage.visits)).sum();
            let mut models = samples
                .iter()
                .filter_map(|stage| stage.model.clone())
                .collect::<Vec<_>>();
            models.sort();
            models.dedup();
            #[expect(
                clippy::cast_precision_loss,
                reason = "Visit counts are small; the mean is for display."
            )]
            let mean_visits = visits as f64 / samples.len() as f64;
            CostInsightStage {
                node_id: node_id.to_owned(),
                runs: samples.len() as u64,
                mean_visits,
                mean_tokens: mean_tokens(samples.iter().map(|stage| stage.usage.tokens)),
                cost: cost_statistics(
                    samples
                        .iter()
                        .filter_map(|stage| priced_cost(&stage.usage))
                        .collect(),
                ),
                models,
            }
        })
        .collect()
}

/// A usage's cost in micros, when it was priced.
fn priced_cost(usage: &Usage) -> Option<u64> {
    usage.cost.map(|cost| cost.usd_micros)
}

/// Mean, median, 80th percentile and range of `costs`; `None` when empty.
fn cost_statistics(mut costs: Vec<u64>) -> Option<CostStatistics> {
    if costs.is_empty() {
        return None;
    }
    costs.sort_unstable();
    let count = costs.len() as u64;
    let sum: u128 = costs.iter().map(|cost| u128::from(*cost)).sum();
    let mean = u64::try_from(sum / u128::from(count)).unwrap_or(u64::MAX);
    Some(CostStatistics {
        count,
        mean_usd_micros: mean,
        median_usd_micros: nearest_rank(&costs, 50)?,
        p80_usd_micros: nearest_rank(&costs, 80)?,
        min_usd_micros: costs[0],
        max_usd_micros: costs[costs.len() - 1],
    })
}

/// The nearest-rank percentile of sorted `values`; `None` when empty.
fn nearest_rank(sorted: &[u64], percentile: usize) -> Option<u64> {
    if sorted.is_empty() {
        return None;
    }
    let rank = (percentile * sorted.len()).div_ceil(100).max(1);
    Some(sorted[rank.min(sorted.len()) - 1])
}

/// Bucket-by-bucket mean of `counts`, rounded down.
fn mean_tokens(counts: impl Iterator<Item = TokenCounts>) -> TokenCounts {
    let mut sum = [0_u128; 6];
    let mut n = 0_u128;
    for tokens in counts {
        n += 1;
        for (slot, value) in sum.iter_mut().zip([
            tokens.input,
            tokens.output,
            tokens.reasoning,
            tokens.cache_read,
            tokens.cache_write,
            tokens.long_cache_write,
        ]) {
            *slot += u128::from(value);
        }
    }
    if n == 0 {
        return TokenCounts::default();
    }
    let mean = |index: usize| u64::try_from(sum[index] / n).unwrap_or(u64::MAX);
    TokenCounts {
        input:            mean(0),
        output:           mean(1),
        reasoning:        mean(2),
        cache_read:       mean(3),
        cache_write:      mean(4),
        long_cache_write: mean(5),
    }
}

#[cfg(test)]
mod tests {
    use lithos_llm::types::{Cost, CostSource};

    use super::*;

    fn usage(input: u64, output: u64, cost_micros: Option<u64>) -> Usage {
        Usage {
            tokens: TokenCounts {
                input,
                output,
                ..TokenCounts::default()
            },
            cost:   cost_micros.map(|usd_micros| Cost {
                usd_micros,
                source: CostSource::Catalog,
            }),
        }
    }

    fn stage(
        node_id: &str,
        visits: u32,
        input: u64,
        cost: Option<u64>,
        model: &str,
    ) -> StageCostSample {
        StageCostSample {
            node_id: node_id.to_owned(),
            visits,
            usage: usage(input, input / 10, cost),
            model: Some(model.to_owned()),
        }
    }

    fn run(size: Option<&str>, stages: Vec<StageCostSample>) -> RunCostSample {
        let total = stages.iter().fold(Usage::default(), |acc, stage| {
            acc.saturating_add(stage.usage)
        });
        RunCostSample {
            workflow_slug: Some("agent-skills".to_owned()),
            workflow_name: "Agent Skills".to_owned(),
            size: size.map(str::to_owned),
            usage: total,
            wall_time_ms: Some(60_000),
            stages,
        }
    }

    #[test]
    fn nearest_rank_percentiles() {
        let values = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        assert_eq!(nearest_rank(&values, 50), Some(5));
        assert_eq!(nearest_rank(&values, 80), Some(8));
        assert_eq!(nearest_rank(&[7], 80), Some(7));
        assert_eq!(nearest_rank(&[], 50), None);
    }

    #[test]
    fn groups_by_workflow_and_size_in_size_order() {
        let samples = vec![
            run(None, vec![stage(
                "build",
                1,
                100,
                Some(1_000),
                "anthropic:opus",
            )]),
            run(Some("L"), vec![stage(
                "build",
                1,
                100,
                Some(9_000),
                "anthropic:opus",
            )]),
            run(Some("S"), vec![stage(
                "build",
                1,
                100,
                Some(2_000),
                "anthropic:opus",
            )]),
            run(Some("S"), vec![stage(
                "build",
                1,
                300,
                Some(4_000),
                "anthropic:opus",
            )]),
        ];
        let insights = aggregate(&samples);
        assert_eq!(insights.runs_considered, 4);
        let sizes = insights
            .groups
            .iter()
            .map(|group| group.size.clone())
            .collect::<Vec<_>>();
        assert_eq!(sizes, vec![
            Some("S".to_owned()),
            Some("L".to_owned()),
            None
        ]);

        let small = &insights.groups[0];
        assert_eq!(small.runs, 2);
        assert_eq!(small.priced_runs, 2);
        let cost = small.cost.as_ref().expect("priced runs have a cost");
        assert_eq!(cost.mean_usd_micros, 3_000);
        assert_eq!(cost.median_usd_micros, 2_000);
        assert_eq!(cost.p80_usd_micros, 4_000);
        assert_eq!(small.mean_tokens.input, 200);
        assert_eq!(small.median_wall_time_ms, Some(60_000));
    }

    #[test]
    fn stages_keep_first_run_order_and_average_over_runs_that_visited_them() {
        let samples = vec![
            run(Some("M"), vec![
                stage("triage", 1, 10, Some(100), "openai:gpt-5"),
                stage("build", 1, 1_000, Some(5_000), "anthropic:opus"),
            ]),
            run(Some("M"), vec![
                stage("triage", 1, 30, Some(300), "openai:gpt-5"),
                stage("build", 2, 3_000, Some(7_000), "anthropic:opus"),
                stage("fix", 3, 600, None, "anthropic:sonnet"),
            ]),
        ];
        let insights = aggregate(&samples);
        let stages = &insights.groups[0].stages;
        let ids = stages
            .iter()
            .map(|stage| stage.node_id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(ids, vec!["triage", "build", "fix"]);

        let build = &stages[1];
        assert_eq!(build.runs, 2);
        assert!((build.mean_visits - 1.5).abs() < f64::EPSILON);
        assert_eq!(build.mean_tokens.input, 2_000);
        assert_eq!(
            build.cost.as_ref().map(|cost| cost.mean_usd_micros),
            Some(6_000)
        );
        assert_eq!(build.models, vec!["anthropic:opus".to_owned()]);

        let fix = &stages[2];
        assert_eq!(fix.runs, 1);
        assert!(fix.cost.is_none(), "an unpriced stage has no cost");
        // The second run is unpriced as a whole: one of its stages has no cost.
        assert_eq!(insights.groups[0].priced_runs, 1);
    }
}
