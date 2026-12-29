import {
  useCallback,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
} from "react";
import {
  Link,
  useLocation,
  useMatches,
  useNavigate,
} from "react-router";
import { AgentSessionActivity } from "@qltysh/fabro-api-client";

import { type SteerBarHandle } from "../components/steer-bar";
import { WaitingTask } from "../components/waiting-task";
import { RetryRunDialog } from "../components/retry-run-dialog";
import { ErrorState } from "../components/state";
import { useToast } from "../components/toast";
import {
  ConfirmDialog,
  SECONDARY_BUTTON_CLASS,
} from "../components/ui";
import { CancelRunDialog } from "../components/cancel-run-dialog";
import { mutateRunListCaches } from "../lib/board-cache";
import { useDemoMode } from "../lib/demo-mode";
import { useTickingNow } from "../lib/time";
import { useSWRConfig } from "swr";
import {
  useArchiveRun,
  useApproveRun,
  useCancelRun,
  useDenyRun,
  useInterruptRun,
  usePreviewRun,
  useUnarchiveRun,
  type LifecycleMutationResult,
} from "../lib/mutations";
import { useRunEvents } from "../lib/run-events";
import { useDocumentTitle } from "../hooks/effects";
import { useRunToasts } from "../hooks/use-run-toasts";
import { useProviders, useRun, useRunQuestions, useRunState } from "../lib/queries";
import { providerNamesById } from "../lib/model-offerings";
import {
  canApprove,
  deleteErrorMessage,
  deleteRun,
  isCancellationPending,
  type LifecycleAction,
} from "../lib/run-actions";
import {
  type ActionGroups,
  focusSteerAfterMenuClose,
} from "./run-detail/actions";
import {
  RunDetailAskFabroShell,
  RunDetailDockedControls,
} from "./run-detail/docked-controls";
import { buildRunFailureView } from "./run-detail/failure";
import { RunFailureBanner } from "./run-detail/failure-banner";
import { RunDetailHeader } from "./run-detail/header";
import {
  createLifecycleToastState,
  lifecycleActionVisibility,
  updateLifecycleToastState,
} from "./run-detail/lifecycle-toasts";
import { buildRunDetailRun } from "./run-detail/model";
import {
  buildRunDetailTabs,
  childRouteLayoutFlags,
  RunDetailOutlet,
  RunDetailTabs,
  runHasSandbox,
} from "./run-detail/tabs-shell";

export const handle = { hideHeader: true, ownsTitle: true };

const RUN_TIMING_REFRESH_INTERVAL_MS = 30_000;

type LifecycleTrigger = () => Promise<LifecycleMutationResult | undefined>;

export interface DockMeasurement {
  identity: string;
  height: number;
}

export function resolveDockClearance(
  dockIdentity: string | null,
  measurement: DockMeasurement | null,
  hasPendingQuestions: boolean,
): string {
  if (dockIdentity === null) return "0px";
  if (measurement?.identity === dockIdentity) {
    return `${measurement.height}px`;
  }
  return hasPendingQuestions ? "18rem" : "5rem";
}

/**
 * The browser tab's title. A run that waits for an answer says so first, so it
 * stands out among background tabs.
 */
export function runDocumentTitle(runTitle: string | undefined, needsAnswer: boolean): string {
  if (!runTitle) return "Task — Fabro";
  return needsAnswer ? `Needs answer: ${runTitle} — Fabro` : `${runTitle} — Fabro`;
}

export default function RunDetail({ params }: { params: { id: string } }) {
  const demoMode = useDemoMode();
  const runQuery = useRun(params.id, RUN_TIMING_REFRESH_INTERVAL_MS);
  const runStateQuery = useRunState(params.id);
  const summary = runQuery.data;
  const run = summary ? buildRunDetailRun(summary) : null;
  const statusKind = runQuery.data?.lifecycle.status.kind;
  const isBlocked = statusKind === "blocked";
  const questionsQuery = useRunQuestions(params.id, isBlocked);
  const pendingQuestions = questionsQuery.data ?? [];
  const { pathname } = useLocation();
  const askFabro = summary?.ask_fabro ?? null;
  const matches = useMatches();
  const basePath = `/runs/${params.id}`;
  const previewMutation = usePreviewRun(params.id);
  const cancelMutation = useCancelRun(params.id);
  const approveMutation = useApproveRun(params.id);
  const denyMutation = useDenyRun(params.id);
  const archiveMutation = useArchiveRun(params.id);
  const unarchiveMutation = useUnarchiveRun(params.id);
  const interruptMutation = useInterruptRun(params.id);
  const navigate = useNavigate();
  const { mutate } = useSWRConfig();
  const [retryDialogOpen, setRetryDialogOpen] = useState(false);
  const [deleteDialogOpen, setDeleteDialogOpen] = useState(false);
  const [cancelDialogOpen, setCancelDialogOpen] = useState(false);
  const [deletePending, setDeletePending] = useState(false);
  const [dockMeasurement, setDockMeasurement] =
    useState<DockMeasurement | null>(null);
  const { push, dismiss } = useToast();
  const lifecycleToastStateRef = useRef(createLifecycleToastState());
  const filesCount = runQuery.data?.diff?.files_changed ?? null;
  const childrenCount = runQuery.data?.children_count ?? null;
  const hasSandbox = runHasSandbox(runStateQuery.data);
  // The coding agent's fold says a round was interrupted and the prompt
  // waits for a steer; the stage's state says the stage is still running,
  // which rules out a stage that ended mid-interrupt and a run recorded
  // before the fold saw its prompts end.
  const waitingForSteer = Object.values(runStateQuery.data?.stages ?? {}).some(
    (stage) =>
      stage.state === "running" &&
      stage.agent?.activity === AgentSessionActivity.WAITING_FOR_STEER,
  );
  const tabs = buildRunDetailTabs({
    hasSandbox,
    filesCount,
    childrenCount,
  });
  const steerBarRef = useRef<SteerBarHandle | null>(null);
  const now = useTickingNow(
    summary != null && summary.timestamps.completed_at == null,
    RUN_TIMING_REFRESH_INTERVAL_MS,
  );
  const { fullHeight, hideSteerBar, answersInHead } = childRouteLayoutFlags(matches);

  useDocumentTitle(runDocumentTitle(run?.title, isBlocked && pendingQuestions.length > 0));
  useRunEvents(params.id);
  useRunToasts(params.id);
  // Provider names only matter to a failed run's banner.
  const providersQuery = useProviders({ enabled: statusKind === "failed" || statusKind === "dead" });
  const providerNames = useMemo(
    () => providerNamesById(providersQuery.data?.data ?? []),
    [providersQuery.data],
  );
  const failure = buildRunFailureView(runStateQuery.data, {
    providerNames,
    lifecycleError: runQuery.data?.lifecycle.error?.message,
  });

  const handleLifecycleMutationResult = useCallback(
    (
      intent: LifecycleAction,
      result: LifecycleMutationResult | undefined,
    ) => {
      updateLifecycleToastState(
        intent,
        result,
        lifecycleToastStateRef,
        { push, dismiss },
      );
    },
    [dismiss, push],
  );
  const triggerLifecycleAction = useCallback(
    async (intent: LifecycleAction, trigger: LifecycleTrigger) => {
      const result = await trigger();
      handleLifecycleMutationResult(intent, result);
    },
    [handleLifecycleMutationResult],
  );
  const handleDockHeightChange = useCallback(
    (identity: string, height: number | null) => {
      setDockMeasurement((current) => {
        if (height !== null) return { identity, height };
        return current?.identity === identity ? null : current;
      });
    },
    [],
  );

  if (runQuery.isLoading && !run) {
    return <div className="py-12" />;
  }

  if (!run || !summary) {
    return (
      <div className="py-12">
        <ErrorState
          title="Task not found"
          description="The task you're looking for doesn't exist or was deleted."
          action={<Link to="/runs" className={SECONDARY_BUTTON_CLASS}>All tasks</Link>}
        />
      </div>
    );
  }

  const visibility = lifecycleActionVisibility(run.lifecycleStatus);
  const previewPending = previewMutation.isMutating;
  const cancelPending = isCancellationPending(summary, cancelMutation.isMutating);
  const approvalActionVisible = canApprove(summary);
  const approvePending = approveMutation.isMutating;
  const denyPending = denyMutation.isMutating;
  const archivePending = archiveMutation.isMutating;
  const unarchivePending = unarchiveMutation.isMutating;
  const handlePreview = async () => {
    const previewWindow = window.open("about:blank", "_blank");
    try {
      const result = await previewMutation.trigger({
        port:            3000,
        expires_in_secs: 3600,
      });
      if (result?.intent === "preview") {
        if (previewWindow) {
          previewWindow.location.href = result.url;
        } else {
          window.open(result.url, "_blank");
        }
      } else {
        previewWindow?.close();
      }
    } catch (error) {
      previewWindow?.close();
      throw error;
    }
  };
  const handleConfirmDelete = async () => {
    setDeletePending(true);
    try {
      await deleteRun(params.id);
      mutateRunListCaches(mutate);
      push({ message: "Task deleted." });
      navigate("/runs");
    } catch (error) {
      push({ message: deleteErrorMessage(error), tone: "error" });
    } finally {
      setDeletePending(false);
      setDeleteDialogOpen(false);
    }
  };
  const hasPendingQuestions = isBlocked && pendingQuestions.length > 0;
  const automationId = summary.automation?.id ?? null;
  const automationAction = automationId
    ? {
      key:      "view-automation",
      label:    "Open its automation",
      onSelect: () => navigate(`/automations/${encodeURIComponent(automationId)}`),
    }
    : {
      key:      "create-automation",
      label:    "Repeat automatically…",
      onSelect: () => navigate(`/automations/new?from_run=${encodeURIComponent(params.id)}`),
    };
  const actionGroups: ActionGroups = {
    operations: [
      ...(hasSandbox
        ? [{
          key:          "preview",
          label:        "Preview",
          pendingLabel: "Opening…",
          pending:      previewPending,
          onSelect:     () => void handlePreview(),
        }]
        : []),
      automationAction,
      {
        key:          "interrupt",
        label:        "Pause the current step",
        pendingLabel: "Pausing…",
        pending:      interruptMutation.isMutating,
        disabled:     statusKind !== "running" || waitingForSteer,
        onSelect:     () => void interruptMutation.trigger(),
      },
      {
        key:      "steer",
        label:    "Tell Fabro something…",
        disabled: statusKind !== "running" || hasPendingQuestions,
        onSelect: () => {
          focusSteerAfterMenuClose(() => steerBarRef.current?.focus());
        },
      },
    ],
    lifecycle: [
      ...(visibility.showRetry
        ? [{
          key:      "retry",
          label:    "Try again",
          onSelect: () => setRetryDialogOpen(true),
        }]
        : []),
      ...(visibility.showArchive
        ? [{
          key:          "archive",
          label:        "Archive",
          pendingLabel: "Archiving…",
          pending:      archivePending,
          onSelect:     () => void triggerLifecycleAction("archive", archiveMutation.trigger),
        }]
        : []),
      ...(visibility.showUnarchive
        ? [{
          key:          "unarchive",
          label:        "Unarchive",
          pendingLabel: "Restoring…",
          pending:      unarchivePending,
          onSelect:     () => void triggerLifecycleAction("unarchive", unarchiveMutation.trigger),
        }]
        : []),
    ],
    destructive: [
      ...(approvalActionVisible
        ? [{
          key:          "deny",
          label:        "Don't start",
          pendingLabel: "Declining…",
          pending:      denyPending,
          onSelect:     () => void triggerLifecycleAction("deny", denyMutation.trigger),
        }]
        : []),
      ...(visibility.showPrimaryCancel
        ? [{
          key:          "cancel",
          label:        "Stop task",
          pendingLabel: "Stopping…",
          pending:      cancelPending,
          onSelect:     () => setCancelDialogOpen(true),
        }]
        : []),
      ...(visibility.showDelete
        ? [{
          key:          "delete",
          label:        "Delete task",
          pendingLabel: "Deleting…",
          pending:      deletePending,
          onSelect:     () => setDeleteDialogOpen(true),
        }]
        : []),
    ],
  };
  // Reserve exactly the dock's rendered height. The constants are only the
  // first frame, before the dock has been measured; a fixed reservation lets
  // a tall question panel cover the content it is asking about.
  // Only a run that is executing has an agent to steer or interrupt.
  const canSteer = statusKind === "running" || waitingForSteer;
  const questionDocked = hasPendingQuestions && !answersInHead;
  const dockIdentity = questionDocked
    ? `${params.id}:interview`
    : hasPendingQuestions || hideSteerBar || !canSteer
      ? null
      : `${params.id}:steer`;
  const dockClearance = resolveDockClearance(
    dockIdentity,
    dockMeasurement,
    hasPendingQuestions,
  );
  const rootStyle = {
    "--fabro-interview-dock-clearance": dockClearance,
  } as CSSProperties;

  return (
    <RunDetailAskFabroShell runId={params.id} askFabro={askFabro}>
      {({ askTrigger, sidebarWidth, isResizing }) => (
        <div
          className={fullHeight ? "flex h-full min-h-0 flex-col" : undefined}
          style={rootStyle}
        >
          <RunDetailHeader
            runId={params.id}
            run={run}
            summary={summary}
            now={now}
            actions={{
              approval: {
                visible: approvalActionVisible && !answersInHead,
                pending: approvePending,
                onApprove: () => void triggerLifecycleAction("approve", approveMutation.trigger),
              },
              menu: {
                runId: params.id,
                groups: actionGroups,
                pending: approvePending,
              },
              askTrigger,
            }}
          >
            {answersInHead && (hasPendingQuestions || approvalActionVisible) && (
              <div className="mt-6">
                <WaitingTask
                  key={pendingQuestions[0]?.id ?? "approval"}
                  run={{ ...run, currentQuestion: pendingQuestions[0] }}
                  moreCount={pendingQuestions.length - 1}
                />
              </div>
            )}
            <RunDetailTabs tabs={tabs} basePath={basePath} pathname={pathname} />
          </RunDetailHeader>

          {failure ? <RunFailureBanner failure={failure} /> : null}

          {retryDialogOpen && (
            <RetryRunDialog
              key={params.id}
              runId={params.id}
              onClose={() => setRetryDialogOpen(false)}
            />
          )}
          <CancelRunDialog
            open={cancelDialogOpen}
            runTitle={run.title}
            pending={cancelMutation.isMutating}
            onConfirm={() => {
              setCancelDialogOpen(false);
              void triggerLifecycleAction("cancel", cancelMutation.trigger);
            }}
            onClose={() => setCancelDialogOpen(false)}
          />
          <ConfirmDialog
            open={deleteDialogOpen}
            title="Delete this task?"
            description={
              <>
                This permanently removes <span className="font-medium text-fg">{run.title}</span> and
                everything recorded about it. It can't be undone.
              </>
            }
            confirmLabel="Delete task"
            pendingLabel="Deleting…"
            pending={deletePending}
            onConfirm={() => void handleConfirmDelete()}
            onCancel={() => setDeleteDialogOpen(false)}
          />

          <RunDetailOutlet fullHeight={fullHeight} docked={dockIdentity !== null} />

          <RunDetailDockedControls
            key={dockIdentity ?? "hidden"}
            runId={params.id}
            dockIdentity={dockIdentity}
            hasPendingQuestions={questionDocked}
            pendingQuestions={pendingQuestions}
            sidebarWidth={sidebarWidth}
            isResizing={isResizing}
            steerBarRef={steerBarRef}
            waitingForSteer={waitingForSteer}
            onHeightChange={handleDockHeightChange}
          />
        </div>
      )}
    </RunDetailAskFabroShell>
  );
}
