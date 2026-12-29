/** Long text that starts at a readable height, with a button for the rest. */
import { useId, useState, type ReactNode } from "react";

/** Roughly what fits in the collapsed height. */
const LONG_TEXT = 700;

export function ExpandableText({ length, children }: { length: number; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const id = useId();
  if (length <= LONG_TEXT) return <div className="max-w-[72ch]">{children}</div>;
  return (
    <div className="max-w-[72ch]">
      <div
        id={id}
        className={open ? undefined : "max-h-60 overflow-hidden mask-b-from-60%"}
      >
        {children}
      </div>
      <button
        type="button"
        onClick={() => setOpen((current) => !current)}
        aria-expanded={open}
        aria-controls={id}
        className="mt-1 inline-flex min-h-11 items-center text-sm font-medium text-tint-sky-ink underline-offset-3 hover:underline"
      >
        {open ? "Show less" : "Read all of it"}
      </button>
    </div>
  );
}
