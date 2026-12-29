/** The on/off switch used by forms and settings. */
import { Switch } from "@headlessui/react";

export function ToggleSwitch({
  checked,
  onChange,
  label,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  label: string;
}) {
  return (
    <Switch
      checked={checked}
      onChange={onChange}
      aria-label={label}
      className="group touch-target inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full bg-fg-muted transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-teal-500 data-checked:bg-teal-500"
    >
      <span className="pointer-events-none inline-block size-5 translate-x-0.5 rounded-full bg-white shadow-sm transition-transform duration-150 group-data-checked:translate-x-[1.375rem]" />
    </Switch>
  );
}
