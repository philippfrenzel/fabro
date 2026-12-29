/** Colours of the file trees from `@pierre/trees`, per theme. */
import { themeToTreeStyles } from "@pierre/trees";
import pierreDark from "@pierre/theme/pierre-dark";
import pierreLight from "@pierre/theme/pierre-light";
import type { CSSProperties } from "react";

import type { ResolvedTheme } from "./appearance";

type TreeThemeStyle = CSSProperties & Record<`--${string}`, string | number>;

const TREE_STYLES: Record<ResolvedTheme, TreeThemeStyle> = {
  dark:  treeStyle(pierreDark),
  light: treeStyle(pierreLight),
};

/** A file tree's colours, on the page's own background instead of the theme's. */
function treeStyle(theme: Parameters<typeof themeToTreeStyles>[0]): TreeThemeStyle {
  return {
    ...(themeToTreeStyles(theme) as TreeThemeStyle),
    backgroundColor:                   "transparent",
    "--trees-bg-override":             "transparent",
    "--trees-padding-inline-override": "0px",
  };
}

/** The file tree's colours for the theme on screen. */
export function treeStyleFor(theme: ResolvedTheme): TreeThemeStyle {
  return TREE_STYLES[theme];
}
