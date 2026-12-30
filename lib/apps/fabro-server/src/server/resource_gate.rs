//! Keeps new runs from starting while the server is short of a resource.
//!
//! `[server.scheduler]` can limit CPU, memory and disk usage. The scheduler
//! asks this gate before it starts a run. While a limit is reached, runnable
//! runs stay queued in order; runs that already execute are not touched.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use fabro_types::settings::server::ServerSchedulerSettings;
use sysinfo::System;
use tracing::info;

use super::{SystemResourceHold, SystemResourceKind, resource_sampler};

/// Shortest time between two measurements. The scheduler also wakes on
/// events, and CPU usage over a few milliseconds says nothing.
const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);
/// Measurements the CPU average covers, so a short spike holds nothing back.
const CPU_SAMPLES: usize = 15;
/// Pause after each start while a limit is set. A fresh run shows no load at
/// first; without the pause, a full queue would start at once.
const START_INTERVAL: Duration = Duration::from_secs(15);

pub(in crate::server) struct ResourceGate {
    state: Mutex<GateState>,
}

struct GateState {
    system:      System,
    /// The first CPU reading has no predecessor to compare with.
    cpu_primed:  bool,
    cpu_samples: VecDeque<f64>,
    last_sample: Option<Instant>,
    last_start:  Option<Instant>,
    holds:       Vec<SystemResourceHold>,
}

/// Used percentages at one moment; `None` where nothing could be measured.
#[derive(Clone, Copy, Debug, Default)]
struct ResourceUsage {
    cpu:    Option<f64>,
    memory: Option<f64>,
    disk:   Option<f64>,
}

impl ResourceGate {
    pub(in crate::server) fn new() -> Self {
        Self {
            state: Mutex::new(GateState {
                system:      System::new(),
                cpu_primed:  false,
                cpu_samples: VecDeque::new(),
                last_sample: None,
                last_start:  None,
                holds:       Vec::new(),
            }),
        }
    }

    /// The limits that keep new runs from starting right now.
    pub(in crate::server) fn holds(&self) -> Vec<SystemResourceHold> {
        self.lock().holds.clone()
    }

    /// Measures the limited resources and records which limits are reached.
    /// Reads the filesystem, so async callers run it on a blocking thread.
    pub(in crate::server) fn refresh(&self, limits: &ServerSchedulerSettings, storage_path: &Path) {
        let mut state = self.lock();
        if !has_limits(limits) {
            state.holds.clear();
            state.last_sample = None;
            return;
        }
        if state
            .last_sample
            .is_none_or(|sampled_at| sampled_at.elapsed() >= SAMPLE_INTERVAL)
        {
            let usage = state.measure(limits, storage_path);
            let holds = reached_limits(limits, usage);
            log_change(&state.holds, &holds);
            state.holds = holds;
            state.last_sample = Some(Instant::now());
        }
    }

    /// How many of `waiting` runs may start now. Counts them as started.
    pub(in crate::server) fn admit(
        &self,
        limits: &ServerSchedulerSettings,
        waiting: usize,
    ) -> usize {
        if waiting == 0 || !has_limits(limits) {
            return waiting;
        }
        let mut state = self.lock();
        if !state.holds.is_empty()
            || state
                .last_start
                .is_some_and(|started_at| started_at.elapsed() < START_INTERVAL)
        {
            return 0;
        }
        state.last_start = Some(Instant::now());
        1
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, GateState> {
        self.state.lock().expect("resource gate lock poisoned")
    }
}

impl GateState {
    fn measure(&mut self, limits: &ServerSchedulerSettings, storage_path: &Path) -> ResourceUsage {
        let mut usage = ResourceUsage::default();
        if limits.max_cpu_percent.is_some() {
            self.system.refresh_cpu_usage();
            if self.cpu_primed {
                if self.cpu_samples.len() == CPU_SAMPLES {
                    self.cpu_samples.pop_front();
                }
                self.cpu_samples
                    .push_back(f64::from(self.system.global_cpu_usage()));
            }
            self.cpu_primed = true;
            usage.cpu = average(&self.cpu_samples);
        }
        if limits.max_memory_percent.is_some() {
            self.system.refresh_memory();
            usage.memory = resource_sampler::measure_memory(&self.system).and_then(|memory| {
                resource_sampler::percent(memory.used_bytes, memory.total_bytes)
            });
        }
        if limits.max_disk_percent.is_some() {
            usage.disk = resource_sampler::storage_disk_percent(storage_path);
        }
        usage
    }
}

fn has_limits(limits: &ServerSchedulerSettings) -> bool {
    limits.max_cpu_percent.is_some()
        || limits.max_memory_percent.is_some()
        || limits.max_disk_percent.is_some()
}

fn average(samples: &VecDeque<f64>) -> Option<f64> {
    let count = u32::try_from(samples.len())
        .ok()
        .filter(|count| *count > 0)?;
    Some(resource_sampler::round_one(
        samples.iter().sum::<f64>() / f64::from(count),
    ))
}

/// Compares usage with the limits. A resource that cannot be measured holds
/// nothing back: otherwise no run would ever start on that platform.
fn reached_limits(
    limits: &ServerSchedulerSettings,
    usage: ResourceUsage,
) -> Vec<SystemResourceHold> {
    [
        (SystemResourceKind::Cpu, usage.cpu, limits.max_cpu_percent),
        (
            SystemResourceKind::Memory,
            usage.memory,
            limits.max_memory_percent,
        ),
        (
            SystemResourceKind::Disk,
            usage.disk,
            limits.max_disk_percent,
        ),
    ]
    .into_iter()
    .filter_map(|(resource, used, limit)| {
        let (used_percent, limit) = (used?, limit?);
        (used_percent >= f64::from(limit)).then_some(SystemResourceHold {
            resource,
            used_percent,
            limit_percent: i64::from(limit),
        })
    })
    .collect()
}

/// Logs when a limit starts or stops holding runs back, not on every sample.
fn log_change(before: &[SystemResourceHold], after: &[SystemResourceHold]) {
    for hold in after {
        if !before.iter().any(|old| old.resource == hold.resource) {
            info!(
                resource = %hold.resource,
                used_percent = hold.used_percent,
                limit_percent = hold.limit_percent,
                "Resource limit reached, new runs wait"
            );
        }
    }
    if after.is_empty() && !before.is_empty() {
        info!("Resource usage below limits, new runs start again");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(cpu: Option<u8>, memory: Option<u8>, disk: Option<u8>) -> ServerSchedulerSettings {
        ServerSchedulerSettings {
            max_concurrent_runs: 5,
            max_cpu_percent:     cpu,
            max_memory_percent:  memory,
            max_disk_percent:    disk,
        }
    }

    #[test]
    fn reached_limits_names_only_resources_at_or_above_their_limit() {
        let usage = ResourceUsage {
            cpu:    Some(79.9),
            memory: Some(85.0),
            disk:   Some(99.0),
        };

        let holds = reached_limits(&limits(Some(80), Some(85), None), usage);

        assert_eq!(holds.len(), 1);
        assert_eq!(holds[0].resource, SystemResourceKind::Memory);
        assert_eq!(holds[0].limit_percent, 85);
    }

    #[test]
    fn unmeasured_resources_hold_nothing_back() {
        let holds = reached_limits(&limits(Some(1), Some(1), Some(1)), ResourceUsage::default());

        assert!(holds.is_empty());
    }

    #[test]
    fn without_limits_every_waiting_run_starts() {
        let gate = ResourceGate::new();

        assert_eq!(gate.admit(&limits(None, None, None), 4), 4);
        assert_eq!(gate.admit(&limits(None, None, None), 4), 4);
    }

    #[test]
    fn with_limits_runs_start_one_at_a_time() {
        let gate = ResourceGate::new();
        let limits = limits(None, Some(100), None);

        assert_eq!(gate.admit(&limits, 4), 1);
        assert_eq!(gate.admit(&limits, 3), 0);
    }

    #[test]
    fn a_reached_limit_admits_nothing_until_it_is_lifted() {
        let gate = ResourceGate::new();
        let storage = Path::new("/");
        // Any machine that runs this test uses at least 1 % of its memory.
        let low = limits(None, Some(1), None);
        gate.refresh(&low, storage);

        assert_eq!(gate.holds().len(), 1);
        assert_eq!(gate.admit(&low, 2), 0);

        let off = limits(None, None, None);
        gate.refresh(&off, storage);
        assert!(gate.holds().is_empty());
        assert_eq!(gate.admit(&off, 2), 2);
    }
}
