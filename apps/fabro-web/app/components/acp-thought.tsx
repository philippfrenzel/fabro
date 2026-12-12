import { useId, useState } from "react";

/**
 * An ACP agent's thought text, collapsed until the user expands it. The text
 * is not rendered at all while collapsed, so it is neither visible nor
 * findable on the page, and it is rendered as plain text because it is the
 * agent's own output.
 */
export function AcpThought({ text }: { text: string }) {
  const [expanded, setExpanded] = useState(false);
  const contentId = useId();

  return (
    <div className="flex flex-col items-start gap-1.5">
      <button
        type="button"
        aria-controls={contentId}
        aria-expanded={expanded}
        onClick={() => setExpanded((current) => !current)}
        className="text-xs text-teal-500 hover:underline focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-teal-500"
      >
        {expanded
          ? "Hide thought"
          : `Show thought (${text.length.toLocaleString()} characters)`}
      </button>
      <div id={contentId} className="w-full">
        {expanded && (
          <p className="wrap-break-word whitespace-pre-wrap text-fg-2">
            {text}
          </p>
        )}
      </div>
    </div>
  );
}
