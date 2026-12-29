import { ChevronDownIcon, ExclamationTriangleIcon } from "@heroicons/react/20/solid";

import type { RunFailureView } from "./failure";

export function RunFailureBanner({ failure }: { failure: RunFailureView }) {
  return (
    <section aria-label="Why this task stopped" className="mt-3 mb-6">
      <details className="group rounded-2xl bg-tint-rose text-tint-rose-ink">
        <summary className="flex cursor-pointer list-none items-start gap-3 rounded-2xl px-4.5 py-4 sm:px-6 focus-visible:outline-2 focus-visible:-outline-offset-1 focus-visible:outline-teal-500 [&::-webkit-details-marker]:hidden">
          <ExclamationTriangleIcon
            className="mt-0.5 size-5 shrink-0"
            aria-hidden="true"
          />
          <span className="min-w-0 flex-1">
            <span className="block text-lg/6 font-semibold text-fg">
              {failure.stage ? (
                <>
                  Stopped at “{failure.stage}”:{" "}
                </>
              ) : null}
              {failure.headline}
            </span>
            <span className="mt-1 block text-base/6 text-fg-2">{failure.nextStep}</span>
          </span>
          <span className="inline-flex shrink-0 items-center gap-1 pt-0.5 text-sm font-medium">
            <span className="group-open:hidden">Details</span>
            <span className="hidden group-open:inline">Hide</span>
            <ChevronDownIcon
              className="size-5 shrink-0 transition-transform group-open:-rotate-180"
              aria-hidden="true"
            />
          </span>
        </summary>
        <dl className="space-y-3 px-4.5 pb-5 sm:px-6 sm:pl-14">
          <div>
            <dt className="mb-1 text-sm font-medium">
              {failure.provider ? "Provider message" : "Message"}
            </dt>
            <dd className="max-h-48 overflow-auto rounded-lg bg-card px-3.5 py-2.5 font-mono text-xs/5 wrap-break-word whitespace-pre-wrap text-fg-2">
              {failure.message}
            </dd>
          </div>
          {failure.output ? (
            <div>
              <dt className="mb-1 text-sm font-medium">
                Output
              </dt>
              <dd>
                <pre className="max-h-48 overflow-auto rounded-lg bg-card px-3.5 py-2.5 font-mono text-xs/5 text-fg-2">
                  {failure.output}
                </pre>
              </dd>
            </div>
          ) : null}
        </dl>
      </details>
    </section>
  );
}
