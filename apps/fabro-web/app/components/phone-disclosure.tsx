import { useState, type ReactNode } from "react";
import { ChevronDownIcon } from "@heroicons/react/20/solid";

import { useMediaQuery } from "../hooks/effects";

/** Matches Tailwind's `md` breakpoint, below which side columns stack. */
const PHONE_QUERY = "(max-width: 767px)";

/** Whether the page is too narrow to show a side column beside its content. */
export function useIsPhone(): boolean {
  return useMediaQuery(PHONE_QUERY);
}

/**
 * On a phone, folds a side column into one full-width button above the page's
 * content, so the content comes first. Wider screens get the children as is.
 * Following a link inside closes it again.
 */
export function PhoneDisclosure({
  label,
  summary,
  children,
}: {
  label: string;
  /** What is selected right now, shown beside the label. */
  summary?: ReactNode;
  children: ReactNode;
}) {
  const phone = useIsPhone();
  const [open, setOpen] = useState(false);
  if (!phone) return <>{children}</>;
  return (
    <div className="rounded-md border border-line bg-panel/60">
      <button
        type="button"
        onClick={() => setOpen((current) => !current)}
        aria-expanded={open}
        className="flex min-h-11 w-full items-center gap-2 px-3 py-2 text-left text-sm"
      >
        <span className="shrink-0 font-medium text-fg-2">{label}</span>
        <span className="min-w-0 flex-1 truncate text-fg-3">{summary}</span>
        <ChevronDownIcon
          className={`size-4 shrink-0 text-fg-3 transition-transform ${open ? "rotate-180" : ""}`}
          aria-hidden="true"
        />
      </button>
      {open && (
        <div
          className="max-h-[50dvh] overflow-y-auto border-t border-line p-2"
          onClick={(event) => {
            if ((event.target as Element).closest("a")) setOpen(false);
          }}
        >
          {children}
        </div>
      )}
    </div>
  );
}
