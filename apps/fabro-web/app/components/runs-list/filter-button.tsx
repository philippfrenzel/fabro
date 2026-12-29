import { CheckIcon, ChevronDownIcon } from "@heroicons/react/24/outline";
import { Menu, MenuButton, MenuItem, MenuItems } from "@headlessui/react";

/** Shared by the filter menus and the toggles beside them. */
export const FILTER_BUTTON_CLASS =
  "inline-flex min-h-11 items-center gap-2 rounded-lg bg-card px-3.5 text-sm font-medium outline-1 -outline-offset-1 transition-colors hover:outline-teal-500";

/** The list a filter button opens. */
export const FILTER_MENU_CLASS =
  "z-20 mt-1 max-h-72 min-w-52 overflow-y-auto rounded-lg bg-panel py-1 text-sm shadow-lg shadow-shade/30 outline-1 -outline-offset-1 outline-line-strong";

export const FILTER_OPTION_CLASS = "flex min-h-10 w-full cursor-pointer items-center justify-between gap-3 px-3.5 text-left";

export type FilterOption<T extends string> = { value: T; label: string };

export function FilterButton<T extends string>({
  label,
  value,
  allValue,
  options,
  onChange,
}: {
  label:    string;
  value:    T;
  allValue: T;
  options:  FilterOption<T>[];
  onChange: (next: T) => void;
}) {
  const active = value !== allValue;
  const activeLabel = options.find((opt) => opt.value === value)?.label;
  return (
    <Menu as="div" className="relative">
      <MenuButton
        className={`${FILTER_BUTTON_CLASS} ${active ? "outline-teal-500 text-fg" : "outline-line-strong text-fg-2"}`}
      >
        <span>{active ? `${label}: ${activeLabel}` : label}</span>
        <ChevronDownIcon className="size-4" aria-hidden="true" />
      </MenuButton>
      <MenuItems
        anchor="bottom start"
        className={FILTER_MENU_CLASS}
      >
        {options.map((option) => (
          <MenuItem key={option.value}>
            {({ focus }) => (
              <button
                type="button"
                onClick={() => onChange(option.value)}
                className={`${FILTER_OPTION_CLASS} ${
                  focus ? "bg-overlay" : ""
                } ${option.value === value ? "text-teal-500" : "text-fg-2"}`}
              >
                <span className="truncate">{option.label}</span>
                {option.value === value && (
                  <CheckIcon className="size-4 shrink-0" aria-hidden="true" />
                )}
              </button>
            )}
          </MenuItem>
        ))}
      </MenuItems>
    </Menu>
  );
}
