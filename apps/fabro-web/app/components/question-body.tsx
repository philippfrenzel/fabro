/**
 * Answer controls for a question an agent asks, shared by the dock on a task's
 * page and the questions above the board.
 */
import { useState } from "react";
import { CheckIcon } from "@heroicons/react/20/solid";
import {
  QuestionType,
  type InterviewOption,
  type InterviewQuestionRecord,
} from "@qltysh/fabro-api-client";

import { ApiError } from "../lib/api-client";
import type { SubmitInterviewAnswerArg } from "../lib/mutations";
import { displayLabel } from "./interview-label";
import {
  DockComposer,
  DOCK_CHOICE_BUTTON,
  DOCK_CHOICE_BUTTON_SELECTED,
} from "./run-dock";
import { Spinner } from "./state";
import { PRIMARY_BUTTON_CLASS } from "./ui";

export type SubmitInterviewAnswer = SubmitInterviewAnswerArg["answer"];

/** What answering takes; both the run's current question and an API question have it. */
export type AnswerableQuestion = Pick<
  InterviewQuestionRecord,
  "question_type" | "options" | "allow_freeform"
>;

/**
 * Options stack into a list once a label is long enough that a row of pills
 * would wrap mid-sentence.
 */
const STACK_LABEL_LENGTH = 40;

/** The answer controls that fit a question's type. */
export function QuestionBody({
  question,
  submitting,
  onSubmit,
}: {
  question: AnswerableQuestion;
  submitting: boolean;
  onSubmit: (answer: SubmitInterviewAnswer) => Promise<boolean>;
}) {
  switch (question.question_type) {
    case QuestionType.YES_NO:
      return <YesNoBody submitting={submitting} onSubmit={onSubmit} />;
    case QuestionType.CONFIRMATION:
      return <ConfirmationBody submitting={submitting} onSubmit={onSubmit} />;
    case QuestionType.MULTI_SELECT:
      return (
        <MultiSelectBody
          options={question.options ?? []}
          submitting={submitting}
          onSubmit={onSubmit}
        />
      );
    case QuestionType.MULTIPLE_CHOICE:
      return (
        <ChoiceBody
          options={question.options ?? []}
          allowFreeform={question.allow_freeform}
          submitting={submitting}
          onSubmit={onSubmit}
        />
      );
    case QuestionType.FREEFORM:
      return (
        <FreeformAnswer
          submitting={submitting}
          onSubmit={onSubmit}
          placeholder="Write your response…"
        />
      );
    default:
      return null;
  }
}

function YesNoBody({
  submitting,
  onSubmit,
}: {
  submitting: boolean;
  onSubmit: (answer: SubmitInterviewAnswer) => Promise<boolean>;
}) {
  return (
    <div className="flex flex-wrap items-center gap-2">
      <button
        type="button"
        aria-label="Answer yes"
        disabled={submitting}
        onClick={() => void onSubmit({ kind: "yes" })}
        className={PRIMARY_BUTTON_CLASS}
      >
        {submitting ? (
          <Spinner className="size-4" />
        ) : (
          <CheckIcon className="size-4" aria-hidden="true" />
        )}
        Yes
      </button>
      {/* react-doctor-disable-next-line react-doctor/design-no-vague-button-label -- Yes/no interview answers conventionally use the literal answer as the visible button label. */}
      <button
        type="button"
        aria-label="Answer no"
        disabled={submitting}
        onClick={() => void onSubmit({ kind: "no" })}
        className={DOCK_CHOICE_BUTTON}
      >
        No
      </button>
    </div>
  );
}

function ConfirmationBody({
  submitting,
  onSubmit,
}: {
  submitting: boolean;
  onSubmit: (answer: SubmitInterviewAnswer) => Promise<boolean>;
}) {
  return (
    <div className="flex flex-wrap items-center gap-2">
      <button
        type="button"
        disabled={submitting}
        onClick={() => void onSubmit({ kind: "yes" })}
        className={PRIMARY_BUTTON_CLASS}
      >
        {submitting ? (
          <Spinner className="size-4" />
        ) : (
          <CheckIcon className="size-4" aria-hidden="true" />
        )}
        Confirm
      </button>
    </div>
  );
}

/**
 * Long labels wrap badly as pills, so they become a stacked list instead.
 */
export function shouldStackOptions(options: InterviewOption[]): boolean {
  return options.some(
    (option) =>
      option.label.length > STACK_LABEL_LENGTH ||
      Boolean(option.description) ||
      Boolean(option.preview),
  );
}

function optionListClass(stacked: boolean): string {
  return stacked
    ? "flex flex-col items-stretch gap-2"
    : "flex flex-wrap items-center gap-2";
}

function ChoiceBody({
  options,
  allowFreeform,
  submitting,
  onSubmit,
}: {
  options: InterviewOption[];
  allowFreeform: boolean;
  submitting: boolean;
  onSubmit: (answer: SubmitInterviewAnswer) => Promise<boolean>;
}) {
  const stacked = shouldStackOptions(options);

  return (
    <div className="space-y-2.5">
      {options.length > 0 && (
        <div className={optionListClass(stacked)}>
          {options.map((option) => (
            <button
              key={option.key}
              type="button"
              disabled={submitting}
              onClick={() => void onSubmit({ kind: "selected", option_key: option.key })}
              className={
                stacked ? `${DOCK_CHOICE_BUTTON} justify-start` : DOCK_CHOICE_BUTTON
              }
            >
              <OptionLabel option={option} />
            </button>
          ))}
        </div>
      )}
      {allowFreeform && (
        <FreeformAnswer
          submitting={submitting}
          onSubmit={onSubmit}
          placeholder={
            options.length > 0
              ? "Or write a custom response…"
              : "Write your response…"
          }
        />
      )}
    </div>
  );
}

function MultiSelectBody({
  options,
  submitting,
  onSubmit,
}: {
  options: InterviewOption[];
  submitting: boolean;
  onSubmit: (answer: SubmitInterviewAnswer) => Promise<boolean>;
}) {
  const [selected, setSelected] = useState<Set<string>>(new Set());

  function toggle(key: string) {
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  }

  const selectedKeys: string[] = [];
  for (const option of options) {
    if (selected.has(option.key)) selectedKeys.push(option.key);
  }

  const stacked = shouldStackOptions(options);

  return (
    <div className="space-y-2.5">
      <div className={optionListClass(stacked)}>
        {options.map((option) => {
          const isSelected = selected.has(option.key);
          const base = isSelected ? DOCK_CHOICE_BUTTON_SELECTED : DOCK_CHOICE_BUTTON;
          return (
            <button
              key={option.key}
              type="button"
              disabled={submitting}
              aria-pressed={isSelected}
              onClick={() => toggle(option.key)}
              className={stacked ? `${base} justify-start` : base}
            >
              {isSelected && <CheckIcon className="size-3.5" aria-hidden="true" />}
              <OptionLabel option={option} />
            </button>
          );
        })}
      </div>
      <div className="flex items-center justify-between gap-3">
        <p className="text-xs text-fg-muted tabular-nums">
          {selectedKeys.length} selected
        </p>
        <button
          type="button"
          disabled={submitting || selectedKeys.length === 0}
          onClick={() => void onSubmit({ kind: "multi_selected", option_keys: selectedKeys })}
          className={PRIMARY_BUTTON_CLASS}
        >
          {submitting ? (
            <Spinner className="size-4" />
          ) : (
            <CheckIcon className="size-4" aria-hidden="true" />
          )}
          Send answer
        </button>
      </div>
    </div>
  );
}

function FreeformAnswer({
  submitting,
  onSubmit,
  placeholder,
}: {
  submitting: boolean;
  onSubmit: (answer: SubmitInterviewAnswer) => Promise<boolean>;
  placeholder: string;
}) {
  return (
    <DockComposer
      onSubmit={(text) => onSubmit({ kind: "text", text })}
      placeholder={placeholder}
      submitLabel="Send"
      submitting={submitting}
      ariaLabel="Interview answer"
    />
  );
}

function OptionLabel({ option }: { option: InterviewOption }) {
  return (
    <span className="text-left">
      <span className="block">{displayLabel(option.label)}</span>
      {option.description && (
        <span className="mt-0.5 block text-xs/5 font-normal text-fg-muted">
          {option.description}
        </span>
      )}
      {option.preview && (
        <span
          data-testid="interview-option-preview"
          className="mt-1 block whitespace-pre-wrap rounded bg-overlay-strong px-2 py-1 font-mono text-xs/4 font-normal text-fg-3"
        >
          {option.preview}
        </span>
      )}
    </span>
  );
}

/** What to tell someone whose answer was not accepted. */
export function interviewSubmitErrorMessage(error: unknown): string {
  if (error instanceof ApiError) {
    return error.requestId
      ? `${error.message} Request ID: ${error.requestId}`
      : error.message;
  }
  return error instanceof Error ? error.message : "Couldn't submit your answer.";
}
