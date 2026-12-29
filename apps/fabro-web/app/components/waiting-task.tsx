/** One thing that waits for a person: a question, or a task asking to start. */
import { useState } from "react";
import { ChatBubbleLeftEllipsisIcon } from "@heroicons/react/24/outline";
import { Link } from "react-router";
import { useSWRConfig } from "swr";
import type { ApiQuestion } from "@qltysh/fabro-api-client";

import type { RunItem } from "../data/runs";
import { mutateRunListCaches } from "../lib/board-cache";
import { useSubmitInterviewAnswer } from "../lib/mutations";
import { approveRun, mapError } from "../lib/run-actions";
import { InlineMarkdown } from "./inline-markdown";
import { QuestionBody, interviewSubmitErrorMessage, type SubmitInterviewAnswer } from "./question-body";
import { ReviewTargetQuestion, safeReviewTarget } from "./review-target-question";
import { useToast } from "./toast";
import { ErrorMessage, PRIMARY_BUTTON_CLASS } from "./ui";

/** What the band needs to know, from a list row or the task's own page. */
export type WaitingRun = Pick<RunItem, "id" | "title" | "question" | "pendingApproval"> & {
  currentQuestion?: RunItem["currentQuestion"] | ApiQuestion;
};

const QUESTION_CLASS = "max-w-[46ch] text-lg/7 font-semibold text-pretty text-fg";

/**
 * The amber band. `linked` names the task and links to it, for lists that mix
 * tasks; on the task's own page the name is already in the title.
 */
export function WaitingTask({
  run,
  linked = false,
  moreCount = 0,
}: {
  run: WaitingRun;
  linked?: boolean;
  /** Further questions that come up once this one is answered. */
  moreCount?: number;
}) {
  const question = run.currentQuestion;
  const [error, setError] = useState<string | null>(null);
  // The next refresh takes the band away; until then it must not take a
  // second answer to the same question.
  const [answeredId, setAnsweredId] = useState<string | null>(null);
  const [approving, setApproving] = useState(false);
  const submitMutation = useSubmitInterviewAnswer(run.id);
  const { mutate } = useSWRConfig();
  const { push } = useToast();

  async function submit(answer: SubmitInterviewAnswer): Promise<boolean> {
    if (!question) return false;
    setError(null);
    try {
      await submitMutation.trigger({ questionId: question.id, answer });
    } catch (caught) {
      setError(interviewSubmitErrorMessage(caught));
      return false;
    }
    setAnsweredId(question.id);
    push({ message: "Thanks. Fabro carries on." });
    mutateRunListCaches(mutate);
    return true;
  }

  async function approve() {
    setError(null);
    setApproving(true);
    try {
      await approveRun(run.id);
      push({ message: "Fabro starts on this task." });
      mutateRunListCaches(mutate);
    } catch (caught) {
      setError(mapError(caught, "approve"));
    } finally {
      setApproving(false);
    }
  }

  const reviewTarget = safeReviewTarget(question?.review_target);
  const needsText = question?.allow_freeform || question?.question_type === "freeform";
  const answered = question != null && answeredId === question.id;

  return (
    <article
      aria-label={linked ? `Waiting for you: ${run.title}` : "Waiting for you"}
      className={`grid gap-x-8 gap-y-4 rounded-2xl bg-tint-amber p-4.5 text-tint-amber-ink sm:px-6 sm:py-5 ${
        needsText ? "" : "lg:grid-cols-[minmax(0,1fr)_auto] lg:items-center"
      }`}
    >
      <div className="min-w-0">
        <p className="mb-1.5 flex items-start gap-2 text-sm/6 font-medium">
          <ChatBubbleLeftEllipsisIcon className="mt-0.5 size-5 shrink-0" aria-hidden="true" />
          {linked ? (
            <Link to={`/runs/${run.id}`} className="touch-target underline underline-offset-3">
              <InlineMarkdown content={run.title} />
            </Link>
          ) : question ? (
            <>
              Fabro needs your answer to carry on
              {moreCount > 0 && ` (${moreCount} more after this)`}
            </>
          ) : (
            "Fabro waits for your go-ahead"
          )}
        </p>
        {reviewTarget ? (
          <ReviewTargetQuestion target={reviewTarget} className={QUESTION_CLASS} />
        ) : (
          <h2 className={QUESTION_CLASS}>
            {question?.text ?? run.question
              ?? (run.pendingApproval ? "May Fabro start on this task?" : "Fabro has a question for you")}
          </h2>
        )}
        {linked && question?.context_display && (
          <Link
            to={`/runs/${run.id}`}
            className="touch-target mt-1.5 inline-block text-sm underline underline-offset-3"
          >
            See what led to this question
          </Link>
        )}
      </div>

      <div className="min-w-0 space-y-2.5">
        {answered ? (
          <p role="status" className="text-sm font-medium">Your answer is on its way.</p>
        ) : question ? (
          <QuestionBody question={question} submitting={submitMutation.isMutating} onSubmit={submit} />
        ) : run.pendingApproval ? (
          <button
            type="button"
            onClick={() => void approve()}
            disabled={approving}
            className={PRIMARY_BUTTON_CLASS}
          >
            {approving ? "Starting…" : "Yes, start"}
          </button>
        ) : linked ? (
          <Link to={`/runs/${run.id}`} className={PRIMARY_BUTTON_CLASS}>Open the task</Link>
        ) : null}
        {error && <ErrorMessage message={error} />}
      </div>
    </article>
  );
}
