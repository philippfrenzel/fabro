/** A task's state in one word or two, on the tint that stands for it. */
import type { ComponentType } from "react";
import type { BoardColumn } from "@qltysh/fabro-api-client";
import {
  ArchiveBoxIcon,
  ArrowPathIcon,
  ChatBubbleLeftEllipsisIcon,
  CheckIcon,
  ClockIcon,
  ExclamationCircleIcon,
} from "@heroicons/react/24/outline";

import { columnStatusDisplay } from "../data/runs";

type Look = { className: string; icon: ComponentType<{ className?: string }> };

const NEXT: Look = { className: "bg-tint-sand text-tint-sand-ink", icon: ClockIcon };
const AWAY: Look = { className: "bg-tint-sand text-tint-sand-ink", icon: ArchiveBoxIcon };

const LOOKS: Record<BoardColumn, Look> = {
  pending:      NEXT,
  runnable:     NEXT,
  initializing: NEXT,
  running:      { className: "bg-tint-sky text-tint-sky-ink", icon: ArrowPathIcon },
  blocked:      { className: "bg-tint-amber text-tint-amber-ink", icon: ChatBubbleLeftEllipsisIcon },
  succeeded:    { className: "bg-tint-mint text-tint-mint-ink", icon: CheckIcon },
  failed:       { className: "bg-tint-rose text-tint-rose-ink", icon: ExclamationCircleIcon },
  archived:     AWAY,
  removing:     AWAY,
};

export function StatusTag({ status, label }: { status: BoardColumn; label?: string }) {
  const { className, icon: Icon } = LOOKS[status];
  return (
    <span className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-sm font-medium whitespace-nowrap ${className}`}>
      <Icon className="size-4 shrink-0" aria-hidden="true" />
      {label ?? columnStatusDisplay[status].label}
    </span>
  );
}
