/** The lanes side by side; on a narrow screen two by two, on a phone one by one. */
import { useCallback, useState } from "react";
import {
  DndContext,
  KeyboardSensor,
  PointerSensor,
  closestCenter,
  useSensor,
  useSensors,
  type DragEndEvent,
} from "@dnd-kit/core";
import { arrayMove, sortableKeyboardCoordinates } from "@dnd-kit/sortable";

import type { Lane } from "../../lib/board-lanes";
import { LaneView } from "./lane-view";

/** Puts `movedId` where `overId` is, when both are in the same lane. */
export function moveWithinLane(lanes: Lane[], movedId: string, overId: string): Lane[] {
  return lanes.map((lane) => {
    const from = lane.items.findIndex((item) => item.id === movedId);
    const to = lane.items.findIndex((item) => item.id === overId);
    return from === -1 || to === -1 ? lane : { ...lane, items: arrayMove(lane.items, from, to) };
  });
}

/** Applies an order chosen by hand; items it doesn't know come last, as loaded. */
export function applyOrder(lanes: Lane[], order: readonly string[]): Lane[] {
  if (order.length === 0) return lanes;
  const rank = new Map(order.map((id, index) => [id, index]));
  const rankOf = (id: string) => rank.get(id) ?? order.length;
  return lanes.map((lane) => ({
    ...lane,
    items: [...lane.items].sort((a, b) => rankOf(a.id) - rankOf(b.id)),
  }));
}

export function BoardView({ lanes }: { lanes: Lane[] }) {
  // Lasts for this visit; the server keeps no order of its own.
  const [order, setOrder] = useState<string[]>([]);
  const ordered = applyOrder(lanes, order);
  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 5 } }),
    useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates }),
  );
  const handleDragEnd = useCallback(
    ({ active, over }: DragEndEvent) => {
      if (!over || active.id === over.id) return;
      const next = moveWithinLane(ordered, String(active.id), String(over.id));
      setOrder(next.flatMap((lane) => lane.items.map((item) => item.id)));
    },
    [ordered],
  );
  return (
    <DndContext sensors={sensors} collisionDetection={closestCenter} onDragEnd={handleDragEnd}>
      <div className="grid gap-3 sm:grid-cols-2 sm:gap-4 lg:auto-cols-fr lg:grid-flow-col lg:grid-cols-none">
        {ordered.map((lane) => <LaneView key={lane.id} lane={lane} />)}
      </div>
    </DndContext>
  );
}
