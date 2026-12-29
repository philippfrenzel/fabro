import { AdjustmentsHorizontalIcon, CheckIcon } from "@heroicons/react/24/outline";
import { Listbox, ListboxButton, ListboxOption, ListboxOptions } from "@headlessui/react";

import { FILTER_BUTTON_CLASS, FILTER_MENU_CLASS, FILTER_OPTION_CLASS } from "./filter-button";
import { TOGGLEABLE_COLUMNS, toggleableColumnLabels } from "./toggleable-column";
import type { ToggleableColumn } from "./toggleable-column";

export function ColumnPickerButton({
  hidden,
  onChange,
}: {
  hidden:   Set<ToggleableColumn>;
  onChange: (next: Set<ToggleableColumn>) => void;
}) {
  const visible = TOGGLEABLE_COLUMNS.filter((col) => !hidden.has(col));
  return (
    <Listbox
      value={visible}
      onChange={(next: ToggleableColumn[]) => {
        const nextHidden = new Set<ToggleableColumn>(TOGGLEABLE_COLUMNS);
        for (const col of next) nextHidden.delete(col);
        onChange(nextHidden);
      }}
      multiple
    >
      <ListboxButton className={`${FILTER_BUTTON_CLASS} outline-line-strong text-fg-2`}>
        <AdjustmentsHorizontalIcon className="size-4" aria-hidden="true" />
        <span>Columns</span>
      </ListboxButton>
      <ListboxOptions
        anchor="bottom end"
        className={FILTER_MENU_CLASS}
      >
        {TOGGLEABLE_COLUMNS.map((col) => (
          <ListboxOption
            key={col}
            value={col}
            className={({ focus }) =>
              `${FILTER_OPTION_CLASS} text-fg-2 ${focus ? "bg-overlay" : ""}`
            }
          >
            {({ selected }) => (
              <>
                <span>{toggleableColumnLabels[col]}</span>
                {selected ? (
                  <CheckIcon className="size-4 shrink-0 text-teal-500" aria-hidden="true" />
                ) : (
                  <span className="size-4 shrink-0" aria-hidden="true" />
                )}
              </>
            )}
          </ListboxOption>
        ))}
      </ListboxOptions>
    </Listbox>
  );
}
