/**
 * How this browser shows Fabro: the light or dark theme and whether technical
 * details are shown everywhere. Both choices live in localStorage and are read
 * through the hooks in `hooks/use-appearance.ts`.
 *
 * `index.template.html` applies the same theme rule before the first paint, so
 * a change to the storage key, the default or the colours belongs in both.
 */
export type ThemeChoice = "light" | "dark" | "system";
export type ResolvedTheme = "light" | "dark";

export const THEME_STORAGE_KEY = "fabro:theme:v1";
export const TECHNICAL_DETAILS_STORAGE_KEY = "fabro:technical-details:v1";

/** Colour of the browser's own bar around the page, per theme. */
export const THEME_COLORS: Record<ResolvedTheme, string> = {
  light: "#c5e6f6",
  dark:  "#0f1729",
};

const listeners = new Set<() => void>();
/** Choices of this visit, for browsers that refuse localStorage. */
const visitValues = new Map<string, string>();

/** The stored value of `key`, or this visit's value when storage is refused. */
function read(key: string): string | null {
  try {
    return window.localStorage.getItem(key) ?? visitValues.get(key) ?? null;
  } catch {
    return visitValues.get(key) ?? null;
  }
}

/** Keeps `value` for the next visit and tells every subscriber. */
function write(key: string, value: string): void {
  visitValues.set(key, value);
  try {
    window.localStorage.setItem(key, value);
    visitValues.delete(key);
  } catch {
    // Storage may be unavailable (private mode); the choice then lasts for this visit.
  }
  for (const listener of listeners) listener();
}

/** Calls `listener` after a change here or in another tab; returns the unsubscribe. */
export function subscribeAppearance(listener: () => void): () => void {
  listeners.add(listener);
  if (typeof window !== "undefined") window.addEventListener?.("storage", listener);
  return () => {
    listeners.delete(listener);
    if (typeof window !== "undefined") window.removeEventListener?.("storage", listener);
  };
}

/** The chosen theme; follows the device until someone chooses. */
export function loadThemeChoice(): ThemeChoice {
  const stored = read(THEME_STORAGE_KEY);
  return stored === "light" || stored === "dark" ? stored : "system";
}

export function saveThemeChoice(choice: ThemeChoice): void {
  write(THEME_STORAGE_KEY, choice);
}

/** Whether run IDs, original status names and similar are shown everywhere. */
export function loadTechnicalDetails(): boolean {
  return read(TECHNICAL_DETAILS_STORAGE_KEY) === "on";
}

export function saveTechnicalDetails(shown: boolean): void {
  write(TECHNICAL_DETAILS_STORAGE_KEY, shown ? "on" : "off");
}

/** The theme to draw for a choice on a device that does or doesn't prefer dark. */
export function resolveTheme(choice: ThemeChoice, deviceIsDark: boolean): ResolvedTheme {
  if (choice === "system") return deviceIsDark ? "dark" : "light";
  return choice;
}

/** Puts the theme on the page: `app.css` keys on `data-theme`. */
export function applyTheme(theme: ResolvedTheme): void {
  document.documentElement.dataset.theme = theme;
  document
    .querySelector('meta[name="theme-color"]')
    ?.setAttribute("content", THEME_COLORS[theme]);
}
