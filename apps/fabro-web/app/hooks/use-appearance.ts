/** React access to the choices in `lib/appearance.ts`. */
import { useEffect, useSyncExternalStore } from "react";

import {
  applyTheme,
  loadTechnicalDetails,
  loadThemeChoice,
  resolveTheme,
  subscribeAppearance,
  type ResolvedTheme,
  type ThemeChoice,
} from "../lib/appearance";
import { useMediaQuery } from "./effects";

/** What was chosen under Settings, Appearance. */
export function useThemeChoice(): ThemeChoice {
  return useSyncExternalStore(subscribeAppearance, loadThemeChoice, () => "system");
}

/** The theme on screen right now. */
export function useResolvedTheme(): ResolvedTheme {
  const deviceIsDark = useMediaQuery("(prefers-color-scheme: dark)");
  return resolveTheme(useThemeChoice(), deviceIsDark);
}

/** Keeps the page's theme in step with the choice and the device. Mount once. */
export function useAppliedTheme(): void {
  const theme = useResolvedTheme();
  useEffect(() => applyTheme(theme), [theme]);
}

/** Whether technical details are shown everywhere. */
export function useTechnicalDetails(): boolean {
  return useSyncExternalStore(subscribeAppearance, loadTechnicalDetails, () => false);
}
