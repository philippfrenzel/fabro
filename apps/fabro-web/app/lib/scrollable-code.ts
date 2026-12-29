/**
 * Lets the keyboard scroll code that is wider than its box.
 *
 * Pierre renders each file into a shadow root, where long lines scroll inside
 * a `<code>` that cannot take focus. Pass this as `onPostRender`. Only blocks
 * that really overflow become a tab stop, so a long list of short diffs adds
 * none.
 */
export function makeScrollableCodeFocusable(host: HTMLElement): void {
  const root = host.shadowRoot ?? host;
  for (const code of root.querySelectorAll<HTMLElement>("code[data-code]")) {
    if (code.scrollWidth > code.clientWidth) {
      code.tabIndex = 0;
    } else {
      code.removeAttribute("tabindex");
    }
  }
}
