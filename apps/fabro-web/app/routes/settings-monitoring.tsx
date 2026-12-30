import type {
  SystemCpuResources,
  SystemDiskResources,
  SystemMemoryResources,
  SystemResourcesResponse,
} from "@qltysh/fabro-api-client";
import { formatBytesAsMemory, formatDurationMs } from "../lib/format";
import { useServerSettings, useSystemInfo, useSystemResources } from "../lib/queries";
import { CleanupPanel } from "../components/cleanup-panel";
import { ResourceHoldNotice } from "../components/resource-hold-notice";
import {
  Badge,
  Mono,
  Muted,
  Panel,
  PanelSkeleton,
  Row,
  SettingsPageIntro,
} from "../components/settings-panel";

export function meta() {
  return [{ title: "Monitoring — Fabro" }];
}

const DESCRIPTION = (
  <>
    How busy the server is, and from which point new tasks wait. Set the limits under{" "}
    <code className="font-mono text-fg-2">[server.scheduler]</code> in{" "}
    <code className="font-mono text-fg-2">settings.toml</code>.
  </>
);

export default function SettingsMonitoring() {
  const resourcesQuery = useSystemResources();
  const resources = resourcesQuery.data;
  const holds = useSystemInfo(5_000).data?.resource_holds;
  const limits = useServerSettings().data?.server.scheduler;

  return (
    <div className="space-y-6">
      <SettingsPageIntro description={DESCRIPTION} />
      <ResourceHoldNotice holds={holds} />
      <RunsPanel />
      {resources ? (
        <>
          <CpuPanel cpu={resources.cpu} limit={limits?.max_cpu_percent} />
          <MemoryPanel memory={resources.memory} limit={limits?.max_memory_percent} />
          <DiskPanel disk={resources.disk} limit={limits?.max_disk_percent} />
          <NotesPanel resources={resources} />
        </>
      ) : (
        <>
          <PanelSkeleton />
          <PanelSkeleton />
          <PanelSkeleton />
        </>
      )}
      <CleanupPanel />
    </div>
  );
}

function RunsPanel() {
  const infoQuery = useSystemInfo(5_000);
  const settingsQuery = useServerSettings();
  const info = infoQuery.data;
  const settings = settingsQuery.data;

  if (!info || !settings) {
    return <PanelSkeleton />;
  }

  const slotsUsed = info.runs?.scheduler_slots_used ?? 0;
  const max = settings.server.scheduler.max_concurrent_runs;
  const percent = max > 0 ? (slotsUsed / max) * 100 : null;

  return (
    <Panel title="Tasks">
      <Row title="At work now" help="Tasks Fabro is working on, out of how many it can do at once.">
        <UsageMeter percent={percent} label={`${slotsUsed} / ${max} slots used`} />
      </Row>
    </Panel>
  );
}

type Limit = number | null | undefined;

function CpuPanel({ cpu, limit }: { cpu: SystemCpuResources; limit: Limit }) {
  if (!cpu.supported) {
    return (
      <Panel title="CPU">
        <UnsupportedRows reason={cpu.unavailable_reason} />
      </Panel>
    );
  }

  return (
    <Panel title="CPU">
      <Row title="Usage" help="Delta-based usage for the visible CPU set.">
        {cpu.usage_percent == null ? (
          <Muted>Collecting sample</Muted>
        ) : (
          <UsageMeter percent={cpu.usage_percent} limit={limit} />
        )}
      </Row>
      <LimitRow limit={limit} help="Compared with the average over the last 15 seconds." />
      <Row title="Sample window" help="Elapsed time since the previous CPU sample.">
        {cpu.sample_window_ms != null ? (
          formatDurationMs(cpu.sample_window_ms, 0)
        ) : (
          <Muted>Unknown</Muted>
        )}
      </Row>
    </Panel>
  );
}

function MemoryPanel({ memory, limit }: { memory: SystemMemoryResources; limit: Limit }) {
  if (!memory.supported) {
    return (
      <Panel title="Memory">
        <UnsupportedRows reason={memory.unavailable_reason} />
      </Panel>
    );
  }

  return (
    <Panel title="Memory">
      <Row title="Usage" help="Memory used within the reported scope.">
        <UsageMeter
          percent={memory.used_percent}
          limit={limit}
          label={
            memory.used_bytes != null && memory.total_bytes != null
              ? `${formatBytesAsMemory(memory.used_bytes, 0)} / ${formatBytesAsMemory(memory.total_bytes, 0)}`
              : undefined
          }
        />
      </Row>
      <LimitRow limit={limit} />
    </Panel>
  );
}

function DiskPanel({ disk, limit }: { disk: SystemDiskResources; limit: Limit }) {
  if (!disk.supported) {
    return (
      <Panel title="Disk">
        <UnsupportedRows reason={disk.unavailable_reason} />
        <Row title="Storage path" help="Configured Fabro storage directory.">
          <Mono>{disk.storage_path}</Mono>
        </Row>
      </Panel>
    );
  }

  return (
    <Panel title="Disk">
      <Row title="Usage" help="Storage filesystem capacity used.">
        <UsageMeter
          percent={disk.used_percent}
          limit={limit}
          label={
            disk.used_bytes != null && disk.total_bytes != null
              ? `${formatBytesAsMemory(disk.used_bytes, 0)} / ${formatBytesAsMemory(disk.total_bytes, 0)}`
              : undefined
          }
        />
      </Row>
      <LimitRow limit={limit} />
    </Panel>
  );
}

function LimitRow({ limit, help }: { limit: Limit; help?: string }) {
  return (
    <Row title="Limit" help={help}>
      {limit == null ? <Muted>None</Muted> : `New tasks wait from ${limit}%`}
    </Row>
  );
}

function NotesPanel({ resources }: { resources: SystemResourcesResponse }) {
  const notes = Array.from(new Set(resources.notes));
  if (notes.length === 0) return null;

  return (
    <Panel title="Notes">
      {notes.map((note) => (
        <Row key={note} title="Note">
          <span className="text-fg-2">{note}</span>
        </Row>
      ))}
    </Panel>
  );
}

function UnsupportedRows({ reason }: { reason: string | null }) {
  return (
    <>
      <Row title="Status">
        <Badge>Unsupported</Badge>
      </Row>
      <Row title="Reason">
        <span className="text-fg-2">{reason ?? "Metric unavailable"}</span>
      </Row>
    </>
  );
}

function UsageMeter({
  percent,
  label,
  limit,
}: {
  percent: number | null | undefined;
  label?: string;
  limit?: Limit;
}) {
  const safePercent = percent == null ? null : Math.min(100, Math.max(0, percent));
  const value = safePercent == null ? "Not available" : formatPercent(safePercent);
  return (
    <div className="min-w-0 space-y-1.5">
      <div className="flex items-baseline justify-between gap-3">
        <span className="truncate text-sm text-fg">{label ?? value}</span>
        {label ? (
          <span className="font-mono text-xs tabular-nums text-fg-muted">{value}</span>
        ) : null}
      </div>
      <meter
        min={0}
        max={100}
        value={safePercent ?? 0}
        aria-label={label ?? "Usage"}
        className="sr-only"
      >
        {value}
      </meter>
      <div className="relative" aria-hidden="true">
        <div className="h-2 overflow-hidden rounded-sm bg-overlay-strong">
          <div
            className="h-full rounded-sm bg-teal-500 transition-[width]"
            style={{ width: `${safePercent ?? 0}%` }}
          />
        </div>
        {limit != null ? (
          <div
            className="absolute -inset-y-1 w-0.5 -translate-x-1/2 rounded-full bg-fg-2"
            style={{ left: `${limit}%` }}
          />
        ) : null}
      </div>
    </div>
  );
}

function formatPercent(value: number) {
  return `${Math.round(value)}%`;
}
