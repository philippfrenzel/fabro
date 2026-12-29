import { afterEach, beforeEach, describe, expect, test } from "bun:test";
import { readFile } from "node:fs/promises";
import { join } from "node:path";

import {
  THEME_COLORS,
  THEME_STORAGE_KEY,
  loadTechnicalDetails,
  loadThemeChoice,
  resolveTheme,
  saveTechnicalDetails,
  saveThemeChoice,
  subscribeAppearance,
} from "./appearance";

const globals = globalThis as { window?: unknown };
let originalWindow: unknown;
let stored: Map<string, string>;

/** A window whose storage works, or throws like a private tab's. */
function installWindow(storageWorks: boolean) {
  const refuse = () => {
    throw new Error("storage is off");
  };
  globals.window = {
    localStorage: storageWorks
      ? { getItem: (key: string) => stored.get(key) ?? null, setItem: (key: string, value: string) => stored.set(key, value) }
      : { getItem: refuse, setItem: refuse },
  };
}

beforeEach(() => {
  originalWindow = globals.window;
  stored = new Map();
  installWindow(true);
});

afterEach(() => {
  globals.window = originalWindow;
});

describe("appearance", () => {
  test("follows the device until someone chooses", () => {
    expect(loadThemeChoice()).toBe("system");
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
  });

  test("a choice beats the device", () => {
    expect(resolveTheme("light", true)).toBe("light");
    expect(resolveTheme("dark", false)).toBe("dark");
  });

  test("remembers choices and tells subscribers", () => {
    let calls = 0;
    const unsubscribe = subscribeAppearance(() => {
      calls += 1;
    });
    saveThemeChoice("light");
    saveTechnicalDetails(true);
    unsubscribe();
    saveThemeChoice("dark");

    expect(calls).toBe(2);
    expect(loadThemeChoice()).toBe("dark");
    expect(loadTechnicalDetails()).toBe(true);
  });

  test("ignores a stored value it does not know", () => {
    stored.set(THEME_STORAGE_KEY, "sepia");
    expect(loadThemeChoice()).toBe("system");
  });

  test("a choice lasts for the visit when storage is refused", () => {
    installWindow(false);
    saveThemeChoice("light");
    expect(loadThemeChoice()).toBe("light");
  });
});

describe("the script that runs before the first paint", () => {
  /** Runs the inline script of index.template.html against a stand-in page. */
  async function paint(choice: string | null, deviceIsDark: boolean) {
    const html = await readFile(join(import.meta.dir, "../../index.template.html"), "utf8");
    const script = html.match(/<script>([\s\S]*?)<\/script>/)![1]!;
    const dataset: Record<string, string> = {};
    let color = "";
    new Function("localStorage", "matchMedia", "document", script)(
      { getItem: (key: string) => (key === THEME_STORAGE_KEY ? choice : null) },
      () => ({ matches: deviceIsDark }),
      {
        documentElement: { dataset },
        querySelector:   () => ({ setAttribute: (_name: string, value: string) => { color = value; } }),
      },
    );
    return { theme: dataset.theme, color };
  }

  test("picks the same theme and colour as the app", async () => {
    for (const choice of ["light", "dark", "system", null] as const) {
      for (const deviceIsDark of [true, false]) {
        const theme = resolveTheme(choice ?? "system", deviceIsDark);
        expect(await paint(choice, deviceIsDark)).toEqual({ theme, color: THEME_COLORS[theme] });
      }
    }
  });
});
