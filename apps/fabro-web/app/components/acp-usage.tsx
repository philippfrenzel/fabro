import type { StageProjection } from "@qltysh/fabro-api-client";

import { formatTokenCount, formatUsdMicros } from "../lib/format";
import { costSourceTag, totalTokens, usageTokenBuckets } from "../lib/usage";

/**
 * What an ACP agent reported about its consumption, or null when the stage
 * carries none: no ACP projection, or one with no turns, tokens or cost yet.
 */
export interface AcpReportedUsage {
  /** Prompt turns, known once the attempt finished. Zero is a value. */
  turns: number | null;
  /** The token buckets, or null when the agent reported no tokens. */
  buckets: { label: string; value: number }[] | null;
  /** The formatted cost, or null when the agent reported none. Zero is a value. */
  cost: string | null;
  /** Where the cost came from (`reported`), when it has a tag. */
  costTag: string | null;
}

/**
 * Read an ACP stage's reported usage off its projection. All-zero token
 * counts are how "the agent reported no tokens" reads on an ACP stage, so
 * they come back as null rather than as zeros, also beside a cost. Nothing
 * is derived: no model, no catalog price.
 */
export function acpReportedUsage(stage: StageProjection | undefined): AcpReportedUsage | null {
  const acp = stage?.acp;
  if (!stage || !acp) return null;
  const turns = acp.turns ?? null;
  const buckets = totalTokens(stage.usage) > 0 ? usageTokenBuckets(stage.usage) : null;
  const cost = formatUsdMicros(stage.usage.cost?.usd_micros);
  if (turns == null && buckets == null && cost == null) return null;
  return { turns, buckets, cost, costTag: costSourceTag(stage.usage.cost) };
}

const VALUE = "text-right font-mono tabular-nums text-fg-2";

/** The rows of the sidebar's ACP usage section. */
export function AcpUsageRows({ usage }: { usage: AcpReportedUsage }) {
  return (
    <dl className="grid grid-cols-[1fr_auto] gap-x-3 gap-y-1 text-xs text-fg-3">
      {usage.turns != null && (
        <>
          <dt>Turns</dt>
          <dd className={VALUE}>{usage.turns.toLocaleString()}</dd>
        </>
      )}
      {usage.buckets ? (
        usage.buckets.map((bucket) => (
          <div key={bucket.label} className="contents">
            <dt>{bucket.label}</dt>
            <dd className={VALUE}>
              {bucket.value === 0 ? "0" : formatTokenCount(bucket.value, { compactDecimal: true })}
            </dd>
          </div>
        ))
      ) : (
        <dt className="col-span-2 text-fg-muted">Tokens not reported</dt>
      )}
      {usage.cost != null && (
        <>
          <dt>{usage.costTag ? `Cost (${usage.costTag})` : "Cost"}</dt>
          <dd className={VALUE}>{usage.cost}</dd>
        </>
      )}
    </dl>
  );
}
