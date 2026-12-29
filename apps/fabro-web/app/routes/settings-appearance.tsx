/** Settings, Appearance: how this browser shows Fabro. */
import { ToggleSwitch } from "../components/toggle-switch";
import { SettingsPageIntro } from "../components/settings-panel";
import { useTechnicalDetails, useThemeChoice } from "../hooks/use-appearance";
import { saveTechnicalDetails, saveThemeChoice, type ThemeChoice } from "../lib/appearance";

export function meta() {
  return [{ title: "Appearance — Fabro" }];
}

const THEME_OPTIONS: { value: ThemeChoice; label: string }[] = [
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
  { value: "system", label: "Same as device" },
];

// Fixed colours: a preview shows its own theme, not the one on screen.
const LIGHT_SHEET = "linear-gradient(#c5e6f6 0 34%, #ffffff 34%)";
const DARK_SHEET = "linear-gradient(#252c3d 0 34%, #0f1729 34%)";
const PREVIEWS: Record<ThemeChoice, { background: string; columns: string[] }> = {
  light:  { background: LIGHT_SHEET, columns: ["#eceee6", "#ffd79b", "#c4ecdd"] },
  dark:   { background: DARK_SHEET, columns: ["#252c3d", "#46362c", "#1b3540"] },
  system: {
    background: `linear-gradient(90deg, transparent 50%, #0f1729 50%), ${LIGHT_SHEET}`,
    columns:    ["#eceee6", "#ffd79b", "#1b3540"],
  },
};

/** A tiny board in the colours of one choice. */
function ThemePreview({ choice }: { choice: ThemeChoice }) {
  const { background, columns } = PREVIEWS[choice];
  return (
    <span
      aria-hidden="true"
      className="flex h-20 items-end gap-1.5 rounded-md px-2.5 outline-1 -outline-offset-1 outline-line sm:h-24"
      style={{ background }}
    >
      {columns.map((color) => (
        <span key={color} className="h-9 flex-1 rounded-t-md sm:h-11" style={{ background: color }} />
      ))}
    </span>
  );
}

export default function SettingsAppearance() {
  const choice = useThemeChoice();
  const technicalDetails = useTechnicalDetails();

  return (
    <div className="space-y-8">
      <SettingsPageIntro description="How Fabro looks and how much it shows you. This applies to this browser only." />

      <fieldset>
        <legend className="text-base font-medium text-fg">Theme</legend>
        <div className="mt-3 grid max-w-2xl grid-cols-3 gap-2 sm:gap-3">
          {THEME_OPTIONS.map((option) => (
            <label
              key={option.value}
              className="flex cursor-pointer flex-col gap-2.5 rounded-xl border border-line-strong bg-panel p-2 pb-3 text-sm font-medium text-fg transition-colors hover:bg-overlay has-checked:border-teal-500 has-checked:outline-2 has-checked:outline-teal-500 has-focus-visible:outline-3 has-focus-visible:outline-offset-2 has-focus-visible:outline-teal-500 sm:p-2.5"
            >
              <input
                type="radio"
                name="theme"
                value={option.value}
                checked={choice === option.value}
                onChange={() => saveThemeChoice(option.value)}
                className="sr-only"
              />
              <ThemePreview choice={option.value} />
              <span className="px-1">{option.label}</span>
            </label>
          ))}
        </div>
      </fieldset>

      <section className="flex max-w-2xl items-start justify-between gap-6 border-t border-line pt-6">
        <div>
          <h2 className="text-base font-medium text-fg">Technical details</h2>
          <p className="mt-1 max-w-[52ch] text-sm/6 text-fg-3">
            Shows run IDs, workflow names, branch sizes and Fabro’s own status
            names on every task. Logs and events are always one click away on the
            task’s page.
          </p>
        </div>
        <ToggleSwitch
          checked={technicalDetails}
          onChange={saveTechnicalDetails}
          label="Show technical details everywhere"
        />
      </section>
    </div>
  );
}
