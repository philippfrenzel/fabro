/** Who, where, how long and how much: the facts about a task in plain words. */
import type { ReactNode } from "react";
import { Link } from "react-router";
import type { Run } from "@qltysh/fabro-api-client";

import { mapRunToRunItem } from "../../data/runs";
import { formatUsdMicros } from "../../lib/format";
import { principalDisplay } from "../../lib/principal-display";
import { plainAgo, plainDuration } from "../../lib/task-sentence";

const LINK_CLASS = "touch-target text-tint-sky-ink underline underline-offset-3";

function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="border-b border-line py-3 first:pt-0">
      <dt className="text-sm/5 text-fg-3">{label}</dt>
      <dd className="mt-0.5 text-base/6 font-medium wrap-anywhere text-fg">{children}</dd>
    </div>
  );
}

export function TaskFacts({ run, now }: { run: Run; now: number }) {
  const item = mapRunToRunItem(run);
  const { created_at: created, completed_at: completed } = run.timestamps;
  const took = (completed ? Date.parse(completed) : now) - Date.parse(created);
  const cost = formatUsdMicros(run.usage.cost?.usd_micros);
  const files = run.diff?.files_changed ?? 0;

  return (
    <section aria-labelledby="task-facts">
      <h2 id="task-facts" className="mb-3 text-xl/7 font-semibold text-fg">About this task</h2>
      <dl>
        {run.repository && <Fact label="Project">{item.repo}</Fact>}
        <Fact label="Workflow">
          <Link to={`/runs?workflow=${encodeURIComponent(item.workflow)}`} className={LINK_CLASS}>
            {item.workflow}
          </Link>
        </Fact>
        <Fact label="Started by">
          {principalDisplay(run.created_by).label}
          <span className="font-normal text-fg-3">, {plainAgo(created, now)}</span>
        </Fact>
        <Fact label={completed ? "Time taken" : "Time so far"}>{plainDuration(Math.max(0, took))}</Fact>
        {cost && (
          <Fact label={completed ? "Cost" : "Cost so far"}>
            <Link to={`/runs/${run.id}/usage`} className={LINK_CLASS}>{cost}</Link>
          </Fact>
        )}
        {files > 0 && (
          <Fact label="Files changed">
            <Link to={`/runs/${run.id}/files`} className={LINK_CLASS}>{files}</Link>
          </Fact>
        )}
        {run.retried_from && (
          <Fact label="Second try of">
            <Link to={`/runs/${encodeURIComponent(run.retried_from)}`} className={LINK_CLASS}>
              an earlier task
            </Link>
          </Fact>
        )}
      </dl>
    </section>
  );
}
