/** Says in one plain sentence where a task stands. */
import { FailureReason } from "@qltysh/fabro-api-client";

import type { RunItem } from "../data/runs";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

const FAILURE_SENTENCES: Record<FailureReason, string> = {
  [FailureReason.WORKFLOW_ERROR]:      "A step didn’t work out.",
  [FailureReason.PUBLISH_FAILED]:      "The changes couldn’t be handed over.",
  [FailureReason.CANCELLED]:           "This task was cancelled.",
  [FailureReason.APPROVAL_DENIED]:     "The start wasn’t approved.",
  [FailureReason.TERMINATED]:          "This task was ended early.",
  [FailureReason.TRANSIENT_INFRA]:     "Fabro lost its connection.",
  [FailureReason.BUDGET_EXHAUSTED]:    "The budget is used up.",
  [FailureReason.LAUNCH_FAILED]:       "Fabro couldn’t start.",
  [FailureReason.BOOTSTRAP_FAILED]:    "Fabro couldn’t start.",
  [FailureReason.SANDBOX_INIT_FAILED]: "Fabro couldn’t set up its workspace.",
};

function count(value: number, unit: string): string {
  return `${value} ${unit}${value === 1 ? "" : "s"}`;
}

/** "3 minutes", "1 hour", "2 days"; "less than a minute" below that. */
export function plainDuration(ms: number): string {
  if (ms < MINUTE) return "less than a minute";
  if (ms < HOUR) return count(Math.floor(ms / MINUTE), "minute");
  if (ms < DAY) return count(Math.floor(ms / HOUR), "hour");
  return count(Math.floor(ms / DAY), "day");
}

/** "just now", "4 minutes ago"; empty for a missing or broken timestamp. */
export function plainAgo(iso: string | undefined, now: number = Date.now()): string {
  const then = iso ? Date.parse(iso) : Number.NaN;
  if (Number.isNaN(then)) return "";
  const ms = Math.max(0, now - then);
  return ms < MINUTE ? "just now" : `${plainDuration(ms)} ago`;
}

type SentenceRun = Pick<
  RunItem,
  "lifecycleStatus" | "failureReason" | "pendingApproval" | "pendingControl" | "createdAt" | "lastEventAt"
>;

/** Where the task stands, for its card, its row and its page. */
export function taskSentence(run: SentenceRun, now: number = Date.now()): string {
  if (run.pendingControl === "cancel") return "Stopping…";
  const last = plainAgo(run.lastEventAt, now);
  switch (run.lifecycleStatus) {
    case "submitted":
    case "pending":
      return run.pendingApproval ? "Waits for your go-ahead." : "Waiting for its turn.";
    case "runnable":
      return "Starts as soon as there is room.";
    case "starting":
      return "Getting ready.";
    case "running": {
      const started = run.createdAt ? Date.parse(run.createdAt) : Number.NaN;
      return Number.isNaN(started)
        ? "Being worked on."
        : `Being worked on for ${plainDuration(Math.max(0, now - started))}.`;
    }
    case "paused":
      return "Paused.";
    case "blocked":
      return "Paused until you answer.";
    case "failed":
      return run.failureReason ? FAILURE_SENTENCES[run.failureReason] : "Something went wrong.";
    case "dead":
      return "Fabro stopped unexpectedly.";
    case "succeeded":
      return last ? `Finished ${last}.` : "Finished.";
    case "archived":
      return last ? `Archived. Last change ${last}.` : "Archived.";
    case "removing":
      return "Being deleted.";
    default:
      return "";
  }
}
