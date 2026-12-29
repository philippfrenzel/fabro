import { Panel } from "./settings-panel";
import { SECONDARY_BUTTON_CLASS } from "./ui";

/** Stands in for a settings list that could not be loaded, with a way to try again. */
export function SettingsLoadError({
  title,
  what,
  onRetry,
}: {
  /** The panel's usual title. */
  title: string;
  /** What failed to load, as it reads after "Couldn't load". */
  what: string;
  onRetry: () => void;
}) {
  return (
    <Panel title={title}>
      <div
        role="alert"
        className="flex flex-wrap items-center justify-between gap-3 px-4 py-4"
      >
        <p className="text-sm text-fg-2">Couldn't load {what}.</p>
        <button type="button" onClick={onRetry} className={SECONDARY_BUTTON_CLASS}>
          Try again
        </button>
      </div>
    </Panel>
  );
}
