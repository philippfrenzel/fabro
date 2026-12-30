import { useState } from "react";
import { useSWRConfig } from "swr";
import useSWRMutation from "swr/mutation";
import type { PruneRunsResponse } from "@qltysh/fabro-api-client";

import { apiData, systemApi } from "../lib/api-client";
import { mutateRunListCaches } from "../lib/board-cache";
import { formatBytesAsMemory } from "../lib/format";
import { queryKeys } from "../lib/query-keys";
import { Panel, Row } from "./settings-panel";
import { ConfirmDialog, ErrorMessage, INPUT_CLASS, SECONDARY_BUTTON_CLASS } from "./ui";

const AGES = [
  { value: "1d", label: "1 day" },
  { value: "7d", label: "7 days" },
  { value: "30d", label: "30 days" },
  { value: "90d", label: "90 days" },
] as const;

const tasks = (count: number) => (count === 1 ? "1 task" : `${count} tasks`);

/**
 * Removes finished tasks above an age, with their files. The server first
 * reports what would go, so nothing is removed unseen.
 */
export function CleanupPanel() {
  const { mutate } = useSWRConfig();
  const [age, setAge] = useState<string>("30d");
  const [confirming, setConfirming] = useState(false);
  const preview = useSWRMutation(
    queryKeys.system.prunePreview(),
    (_key, { arg }: { arg: string }) =>
      apiData<PruneRunsResponse>(() => systemApi.pruneRuns({ dry_run: true, older_than: arg })),
  );
  const removal = useSWRMutation(
    queryKeys.system.prune(),
    (_key, { arg }: { arg: string }) =>
      apiData<PruneRunsResponse>(() => systemApi.pruneRuns({ dry_run: false, older_than: arg })),
  );

  const changeAge = (next: string) => {
    setAge(next);
    preview.reset();
    removal.reset();
  };
  const check = () => {
    removal.reset();
    // The hook keeps the error for display below.
    void preview.trigger(age).catch(() => {});
  };
  const remove = async () => {
    try {
      await removal.trigger(age);
    } catch {
      // The hook keeps the error for display below.
    }
    preview.reset();
    setConfirming(false);
    void mutate(queryKeys.system.info());
    void mutate(queryKeys.system.resources());
    mutateRunListCaches(mutate);
  };

  const found = preview.data;
  const count = found?.total_count ?? 0;
  const size = formatBytesAsMemory(found?.total_size_bytes ?? 0);

  return (
    <Panel title="Clean up">
      <Row
        title="Remove old tasks"
        help="Finished, failed and stopped tasks go with their history, saved files, logs and the workspace Fabro made for them. Tasks still at work stay, and so do pull requests and branches on GitHub."
      >
        <div className="space-y-3">
          <div className="flex flex-wrap items-center gap-3">
            <select
              aria-label="Finished more than"
              value={age}
              disabled={preview.isMutating || removal.isMutating}
              onChange={(event) => changeAge(event.target.value)}
              className={`${INPUT_CLASS} sm:w-auto`}
            >
              {AGES.map(({ value, label }) => (
                <option key={value} value={value}>
                  Older than {label}
                </option>
              ))}
            </select>
            <button
              type="button"
              onClick={check}
              disabled={preview.isMutating || removal.isMutating}
              className={SECONDARY_BUTTON_CLASS}
            >
              {preview.isMutating ? "Checking…" : "Check what can go"}
            </button>
          </div>
          {found && count === 0 ? <p className="text-fg-3">Nothing to remove.</p> : null}
          {found && count > 0 ? (
            <div className="space-y-3">
              <p>
                {tasks(count)} can go, which frees about {size}.
              </p>
              <button
                type="button"
                onClick={() => setConfirming(true)}
                className={SECONDARY_BUTTON_CLASS}
              >
                Remove {tasks(count)}…
              </button>
            </div>
          ) : null}
          {removal.data ? <RemovalResult result={removal.data} /> : null}
          {preview.error ? (
            <ErrorMessage message="Couldn’t check what can go. Try again." />
          ) : null}
          {removal.error ? (
            <ErrorMessage message="The clean-up didn’t finish. Check again to see what is left." />
          ) : null}
        </div>
      </Row>
      <ConfirmDialog
        open={confirming}
        title={`Remove ${tasks(count)}?`}
        description="Their history, saved files, logs and workspaces are deleted for good, including work that was never pushed. This can’t be undone."
        confirmLabel="Remove"
        pendingLabel="Removing…"
        pending={removal.isMutating}
        onConfirm={() => void remove()}
        onCancel={() => setConfirming(false)}
      />
    </Panel>
  );
}

function RemovalResult({ result }: { result: PruneRunsResponse }) {
  const failed = result.failed_count ?? 0;
  return (
    <p role="status">
      Removed {tasks(result.deleted_count ?? 0)}, about{" "}
      {formatBytesAsMemory(result.freed_bytes ?? 0)} freed.
      {failed > 0 ? ` ${tasks(failed)} couldn’t be removed; the server log says why.` : null}
    </p>
  );
}
