import { useCallback, useState } from "react";
import { ArrowRightIcon, ChevronRightIcon } from "@heroicons/react/20/solid";
import type { ApiQuestion } from "@qltysh/fabro-api-client";

import { useSubmitInterviewAnswer } from "../lib/mutations";
import {
  QuestionBody,
  interviewSubmitErrorMessage,
  type SubmitInterviewAnswer,
} from "./question-body";
import {
  ReviewTargetQuestion,
  safeReviewTarget,
} from "./review-target-question";
import {
  RunDockShell,
  DOCK_HEADER_BUTTON,
} from "./run-dock";
import { Markdown } from "./markdown";
import { ErrorMessage } from "./ui";

export { shouldStackOptions } from "./question-body";

/** Shared by the plain question text and the review target rendering. */
const QUESTION_TEXT = "max-w-[78ch] text-base/6 font-medium text-pretty text-fg";

export interface InterviewDockProps {
  runId: string;
  questions: ApiQuestion[];
}

export function InterviewDock({ runId, questions }: InterviewDockProps) {
  const [activeIndex, setActiveIndex] = useState(0);

  const safeIndex = activeIndex < questions.length ? activeIndex : 0;
  const question = questions[safeIndex];

  if (!question) return null;

  const moreCount = questions.length - 1;

  return (
    // Keyed by question id, so a new question always arrives expanded with an
    // empty composer. A collapsed panel can never silently block a run.
    <InterviewQuestionDock
      key={question.id}
      runId={runId}
      question={question}
      moreCount={moreCount}
      onCycle={() =>
        setActiveIndex((index) => (index + 1) % questions.length)
      }
    />
  );
}

function InterviewQuestionDock({
  runId,
  question,
  moreCount,
  onCycle,
}: {
  runId: string;
  question: ApiQuestion;
  moreCount: number;
  onCycle: () => void;
}) {
  const submitMutation = useSubmitInterviewAnswer(runId);
  const [error, setError] = useState<string | null>(null);
  const [collapsed, setCollapsed] = useState(false);
  const submitting = submitMutation.isMutating;
  const reviewTarget = safeReviewTarget(question.review_target);

  const submit = useCallback(
    async (answer: SubmitInterviewAnswer) => {
      setError(null);
      try {
        await submitMutation.trigger({ questionId: question.id, answer });
        return true;
      } catch (caught) {
        setError(interviewSubmitErrorMessage(caught));
        return false;
      }
    },
    [question.id, submitMutation],
  );

  return (
    <RunDockShell
      label="Fabro’s question"
      tone="waiting"
      status="Fabro needs your answer"
      stage={question.stage}
      peek={question.text}
      collapsed={collapsed}
      onCollapsedChange={setCollapsed}
      headerActions={
        moreCount > 0 && (
          <button
            type="button"
            onClick={onCycle}
            className={DOCK_HEADER_BUTTON}
          >
            <span className="tabular-nums">{moreCount}</span> more waiting
            <ArrowRightIcon className="size-3" aria-hidden="true" />
          </button>
        )
      }
      body={
        <>
          {reviewTarget ? (
            <ReviewTargetQuestion
              target={reviewTarget}
              className={QUESTION_TEXT}
            />
          ) : (
            <p className={QUESTION_TEXT}>{question.text}</p>
          )}
          {question.context_display && (
            <ContextPanel text={question.context_display} />
          )}
        </>
      }
      actions={
        <>
          <QuestionBody
            question={question}
            submitting={submitting}
            onSubmit={submit}
          />
          {error && <ErrorMessage message={error} />}
        </>
      }
    />
  );
}

/**
 * Context arrives collapsed. It repeats material the operator has usually
 * already read in the stage stream above, so it earns a line rather than a
 * standing panel.
 */
function ContextPanel({ text }: { text: string }) {
  return (
    <details className="group rounded-lg bg-panel-alt outline-1 -outline-offset-1 outline-line">
      <summary className="flex cursor-pointer list-none items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium text-fg-muted transition-colors hover:text-fg-3 focus-visible:outline-2 focus-visible:-outline-offset-1 focus-visible:outline-teal-500 [&::-webkit-details-marker]:hidden">
        <ChevronRightIcon
          className="size-3 shrink-0 transition-transform group-open:rotate-90"
          aria-hidden="true"
        />
        What led to this question
        <span className="ml-auto truncate pl-3 text-xs font-normal group-open:hidden">
          {contextPreview(text)}
        </span>
      </summary>
      <div className="max-h-96 overflow-y-auto px-3 pb-2.5">
        <Markdown content={text} />
      </div>
    </details>
  );
}

/**
 * First line of the context, for the collapsed summary. The context is
 * usually Markdown, so the line is shown without its syntax: no heading,
 * quote or list markers, emphasis, code ticks or link targets.
 */
export function contextPreview(text: string): string {
  let lineStart = 0;
  while (lineStart < text.length) {
    const newline = text.indexOf("\n", lineStart);
    const lineEnd = newline === -1 ? text.length : newline;
    const line = stripInlineMarkdown(text.slice(lineStart, lineEnd));
    if (line) {
      return line.length > 60 ? `${line.slice(0, 60).trimEnd()}…` : line;
    }
    if (newline === -1) break;
    lineStart = newline + 1;
  }
  return "";
}

/** One line of Markdown reduced to its readable text. */
function stripInlineMarkdown(line: string): string {
  return line
    .replace(/^\s*(?:>\s*)*(?:#{1,6}\s+|[-*+]\s+|\d+[.)]\s+)?/, "")
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/(\*\*|\*|`)(\S(?:.*?\S)?)\1/g, "$2")
    .trim();
}
