/** A task on the board. The whole card opens it. */
import { useCallback, useRef } from "react";
import { useSortable } from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { Link } from "react-router";

import type { RunItem } from "../../data/runs";
import { taskSentence } from "../../lib/task-sentence";
import { InlineMarkdown } from "../inline-markdown";
import { PullRequestChip } from "../pull-request-chip";
import { TechnicalLine } from "../technical-line";
import { TaskProgress } from "./task-progress";

function TaskCard({ run }: { run: RunItem }) {
  return (
    <article className="relative rounded-xl bg-card px-4 py-3.5 shadow-card transition-transform duration-150 ease-out hover:-translate-y-0.5">
      {/* The link covers the whole card; other controls sit above it. Native
          link dragging is off so that it doesn't take over the card's drag. */}
      <Link
        to={`/runs/${run.id}`}
        draggable={false}
        className="block outline-none after:absolute after:inset-0 after:rounded-xl focus-visible:after:outline-3 focus-visible:after:outline-offset-2 focus-visible:after:outline-teal-500"
      >
        <h3 className="text-base/6 font-medium text-pretty wrap-anywhere text-fg">
          <InlineMarkdown content={run.title} />
        </h3>
      </Link>
      <p className="mt-0.5 truncate text-sm text-fg-3">{run.repo}</p>
      {run.lifecycleStatus === "running" && <TaskProgress run={run} />}
      <p className="mt-1 text-sm text-fg-3">{taskSentence(run)}</p>
      {run.pullRequestUrl && run.number != null && (
        <PullRequestChip
          number={run.number}
          url={run.pullRequestUrl}
          className="touch-target relative z-10 mt-2 inline-flex items-center gap-1.5 text-sm font-medium text-teal-500"
          iconClassName="size-4 shrink-0"
        />
      )}
      <TechnicalLine run={run} className="mt-2" />
    </article>
  );
}

/** A card that can be moved within its lane by mouse, touch or keyboard. */
export function SortableTaskCard({ run }: { run: RunItem }) {
  const {
    attributes,
    listeners,
    setNodeRef,
    setActivatorNodeRef,
    transform,
    transition,
    isDragging,
  } = useSortable({ id: run.id });
  // Without an activator dnd-kit picks the card up on Enter anywhere inside
  // it, so the link and buttons never get the key.
  const setCardRef = useCallback(
    (node: HTMLDivElement | null) => {
      setNodeRef(node);
      setActivatorNodeRef(node);
    },
    [setNodeRef, setActivatorNodeRef],
  );
  const wasDragging = useRef(false);
  if (isDragging) wasDragging.current = true;
  return (
    <div
      ref={setCardRef}
      style={{
        transform: CSS.Transform.toString(transform),
        transition,
        opacity:  isDragging ? 0.5 : undefined,
        position: "relative",
        zIndex:   isDragging ? 10 : undefined,
      }}
      {...attributes}
      {...listeners}
      // Not the default "button": the card holds a link.
      role="group"
      aria-label={run.title}
      className="rounded-xl"
      onClickCapture={(event) => {
        if (wasDragging.current) {
          event.preventDefault();
          event.stopPropagation();
          wasDragging.current = false;
        }
      }}
    >
      <TaskCard run={run} />
    </div>
  );
}
