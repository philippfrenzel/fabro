import useSWR from "swr";

/** Served by the issue webhook service next to Fabro, not by the Fabro API. */
export const ISSUE_HOOKS_STATUS_PATH = "/hooks/status";

const REFRESH_INTERVAL_MS = 15_000;

export type IssueHookOutcome = "queued" | "started" | "already_running" | "failed" | "ignored";

/** One time the trigger label was set on an issue. */
export interface IssueHookEvent {
  at:      string;
  repo:    string;
  issue:   number;
  outcome: IssueHookOutcome;
  detail:  string | null;
  run_id:  string | null;
}

export interface IssueHookRepo {
  name:  string;
  state: "active" | "disabled" | "error";
}

export interface IssueHooksStatus {
  synced_at: string | null;
  repos:     IssueHookRepo[];
  events:    IssueHookEvent[];
}

/**
 * Loads the webhook service's state. Without a proxy route for the service the
 * request reaches Fabro, which answers with the app's HTML, so anything but
 * JSON means the service is not connected.
 */
export async function fetchIssueHooksStatus(): Promise<IssueHooksStatus> {
  const response = await fetch(ISSUE_HOOKS_STATUS_PATH, { headers: { Accept: "application/json" } });
  if (!response.ok || !response.headers.get("content-type")?.includes("application/json")) {
    throw new Error(`The webhook service did not answer (HTTP ${response.status}).`);
  }
  return (await response.json()) as IssueHooksStatus;
}

export function useIssueHooks() {
  return useSWR<IssueHooksStatus>(["issue-hooks", "status"], fetchIssueHooksStatus, {
    refreshInterval: REFRESH_INTERVAL_MS,
  });
}
