/**
 * The page's title area. Inside the app shell it is drawn in the coloured
 * band under the navigation; a page rendered on its own (tests, embedding)
 * shows it in place.
 */
import { createContext, useContext, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { ChevronLeftIcon } from "@heroicons/react/20/solid";
import { Link } from "react-router";

/**
 * The band's element: undefined without a shell, null until the shell's
 * element is on the page.
 */
export const PageHeadSlotContext = createContext<HTMLElement | null | undefined>(undefined);

/** Draws `children` in the band. */
export function PageHeadSlot({ children }: { children: ReactNode }) {
  const slot = useContext(PageHeadSlotContext);
  if (slot === undefined) return <>{children}</>;
  return slot ? createPortal(children, slot) : null;
}

/** Link back to the list a page came from, above its title. */
export function BackLink({ to, children }: { to: string; children: ReactNode }) {
  return (
    <Link
      to={to}
      className="-ml-1 inline-flex min-h-11 items-center gap-1 text-sm font-medium text-tint-sky-ink hover:underline"
    >
      <ChevronLeftIcon className="size-5" aria-hidden="true" />
      {children}
    </Link>
  );
}

/** A page's title, one line about it, and the page's own actions. */
export function PageHead({
  title,
  description,
  back,
  actions,
  children,
}: {
  title: ReactNode;
  description?: ReactNode;
  back?: { to: string; label: string };
  actions?: ReactNode;
  /** Shown under the title row, still inside the band. */
  children?: ReactNode;
}) {
  return (
    <PageHeadSlot>
      {back && <BackLink to={back.to}>{back.label}</BackLink>}
      <div className="flex flex-wrap items-center justify-between gap-x-8 gap-y-4">
        <div className="min-w-0">
          <h1 className="text-[1.6875rem]/8 font-semibold tracking-tight text-balance text-fg sm:text-[2rem]/9">
            {title}
          </h1>
          {description && (
            <p className="mt-1.5 max-w-[62ch] text-base/6 text-pretty text-tint-sky-ink">{description}</p>
          )}
        </div>
        {actions && <div className="flex flex-wrap items-center gap-3 max-sm:w-full">{actions}</div>}
      </div>
      {children}
    </PageHeadSlot>
  );
}
