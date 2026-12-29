import { describe, expect, test } from "bun:test";

import { makeScrollableCodeFocusable } from "./scrollable-code";

/** A stand-in for one of Pierre's `<code>` blocks; bun:test has no layout. */
function codeBlock(scrollWidth: number, clientWidth: number) {
  return {
    scrollWidth,
    clientWidth,
    tabIndex: -1,
    removed: false,
    removeAttribute() {
      this.removed = true;
    },
  };
}

describe("makeScrollableCodeFocusable", () => {
  test("adds a tab stop only to code that overflows", () => {
    const wide = codeBlock(900, 300);
    const narrow = codeBlock(300, 300);
    const host = { shadowRoot: { querySelectorAll: () => [wide, narrow] } };

    makeScrollableCodeFocusable(host as unknown as HTMLElement);

    expect(wide.tabIndex).toBe(0);
    expect(wide.removed).toBe(false);
    expect(narrow.tabIndex).toBe(-1);
    expect(narrow.removed).toBe(true);
  });
});
