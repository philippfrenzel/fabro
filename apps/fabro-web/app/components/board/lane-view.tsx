/** One tinted lane of the board. */
import { useState, type ComponentType } from "react";
import { Menu, MenuButton, MenuItem, MenuItems } from "@headlessui/react";
import { EllipsisVerticalIcon } from "@heroicons/react/20/solid";
import {
  ArchiveBoxIcon,
  ArrowPathIcon,
  CheckIcon,
  ClockIcon,
  ExclamationCircleIcon,
} from "@heroicons/react/24/outline";
import { SortableContext, verticalListSortingStrategy } from "@dnd-kit/sortable";
import { useSWRConfig } from "swr";

import { mutateRunListCaches } from "../../lib/board-cache";
import { LANE_TITLES, type Lane, type LaneId } from "../../lib/board-lanes";
import { archiveRuns, canArchive } from "../../lib/run-actions";
import { summarizeBatchLifecycleAction } from "../runs-list/batch-lifecycle";
import { useToast } from "../toast";
import { SortableTaskCard } from "./task-card";

const LANE_LOOK: Record<LaneId, { tint: string; ink: string; icon: ComponentType<{ className?: string }> }> = {
  next:      { tint: "bg-tint-sand", ink: "text-tint-sand-ink", icon: ClockIcon },
  running:   { tint: "bg-tint-sky", ink: "text-tint-sky-ink", icon: ArrowPathIcon },
  failed:    { tint: "bg-tint-rose", ink: "text-tint-rose-ink", icon: ExclamationCircleIcon },
  succeeded: { tint: "bg-tint-mint", ink: "text-tint-mint-ink", icon: CheckIcon },
  archived:  { tint: "bg-tint-sand", ink: "text-tint-sand-ink", icon: ArchiveBoxIcon },
};

/** Cards shown before "Show all": the lanes scroll with the page. */
const SHOWN = 8;

/** Archives everything in the lane that has ended. Absent when nothing has. */
function LaneMenu({ lane, ink }: { lane: Lane; ink: string }) {
  const archivable = lane.items.filter((item) => canArchive(item.lifecycleStatus));
  const [pending, setPending] = useState(false);
  const { mutate } = useSWRConfig();
  const { push } = useToast();

  if (archivable.length === 0) return null;

  async function handleArchiveAll() {
    if (pending) return;
    setPending(true);
    const total = archivable.length;
    try {
      const response = await archiveRuns(archivable.map((item) => item.id));
      push(summarizeBatchLifecycleAction("Archive", response.summary));
    } catch {
      push(summarizeBatchLifecycleAction("Archive", { requested: total, succeeded: 0, failed: total }));
    } finally {
      setPending(false);
      mutateRunListCaches(mutate);
    }
  }

  const title = `Actions for ${LANE_TITLES[lane.id]}`;
  return (
    <Menu>
      <MenuButton
        type="button"
        disabled={pending}
        title={title}
        aria-label={title}
        className={`touch-target -mr-1 flex size-8 shrink-0 items-center justify-center rounded-md transition-colors hover:bg-card/60 disabled:cursor-not-allowed disabled:opacity-60 ${ink}`}
      >
        <EllipsisVerticalIcon className="size-5" aria-hidden="true" />
      </MenuButton>
      <MenuItems
        transition
        anchor={{ to: "bottom end", gap: 4 }}
        className="z-20 w-52 origin-top-right rounded-lg bg-panel py-1 shadow-lg shadow-shade/30 outline-1 -outline-offset-1 outline-line-strong transition data-closed:scale-95 data-closed:opacity-0 data-enter:duration-100 data-enter:ease-out data-leave:duration-75 data-leave:ease-in"
      >
        <MenuItem>
          <button
            type="button"
            onClick={handleArchiveAll}
            disabled={pending}
            className="flex min-h-11 w-full items-center justify-between gap-3 px-3.5 text-left text-sm text-fg-2 data-focus:bg-overlay data-focus:text-fg data-focus:outline-hidden disabled:cursor-not-allowed disabled:opacity-60"
          >
            <span>{pending ? "Archiving…" : "Archive all"}</span>
            <span className="tabular-nums text-fg-3">{archivable.length}</span>
          </button>
        </MenuItem>
      </MenuItems>
    </Menu>
  );
}

export function LaneView({ lane }: { lane: Lane }) {
  const [showAll, setShowAll] = useState(false);
  const { tint, ink, icon: Icon } = LANE_LOOK[lane.id];
  const shown = showAll ? lane.items : lane.items.slice(0, SHOWN);
  const titleId = `lane-${lane.id}`;
  return (
    <section
      aria-labelledby={titleId}
      className={`flex min-w-0 flex-col rounded-2xl px-3 pt-3 pb-3.5 lg:min-h-72 ${tint}`}
    >
      <div className={`mb-2 flex min-h-9 items-center gap-2 px-1.5 ${ink}`}>
        <Icon className="size-5 shrink-0" aria-hidden="true" />
        <h2 id={titleId} className="text-[1.0625rem] font-semibold">{LANE_TITLES[lane.id]}</h2>
        <span className="ml-auto font-medium tabular-nums">{lane.items.length}</span>
        <LaneMenu lane={lane} ink={ink} />
      </div>
      {lane.items.length === 0 ? (
        <p className={`px-1.5 pb-1 text-sm ${ink}`}>Nothing here right now.</p>
      ) : (
        <SortableContext items={shown.map((item) => item.id)} strategy={verticalListSortingStrategy}>
          <div className="flex flex-col gap-2.5">
            {shown.map((item) => <SortableTaskCard key={item.id} run={item} />)}
          </div>
        </SortableContext>
      )}
      {lane.items.length > SHOWN && (
        <button
          type="button"
          onClick={() => setShowAll((current) => !current)}
          className={`mt-2.5 min-h-11 rounded-lg text-sm font-medium transition-colors hover:bg-card/60 ${ink}`}
        >
          {showAll ? "Show fewer" : `Show all ${lane.items.length}`}
        </button>
      )}
    </section>
  );
}
