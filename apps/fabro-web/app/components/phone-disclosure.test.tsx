import { afterEach, describe, expect, test } from "bun:test";
import TestRenderer, { act } from "react-test-renderer";

import { PhoneDisclosure } from "./phone-disclosure";

const globals = globalThis as { window?: unknown; IS_REACT_ACT_ENVIRONMENT?: boolean };
const originalWindow = globals.window;

/** Renders the disclosure on a screen that does or doesn't match the phone query. */
function renderDisclosure(phone: boolean) {
  globals.IS_REACT_ACT_ENVIRONMENT = true;
  globals.window = {
    matchMedia: () => ({
      matches:             phone,
      addEventListener:    () => undefined,
      removeEventListener: () => undefined,
    }),
  };
  let renderer!: TestRenderer.ReactTestRenderer;
  act(() => {
    renderer = TestRenderer.create(
      <PhoneDisclosure label="Stages" summary="Plan"><p>All stages</p></PhoneDisclosure>,
    );
  });
  return renderer;
}

describe("PhoneDisclosure", () => {
  afterEach(() => {
    globals.window = originalWindow;
    delete globals.IS_REACT_ACT_ENVIRONMENT;
  });

  test("shows its content without a button on wide screens", () => {
    const renderer = renderDisclosure(false);
    expect(renderer.root.findAllByType("button")).toHaveLength(0);
    expect(renderer.root.findAllByType("p")).toHaveLength(1);
  });

  test("folds its content on a phone until opened", () => {
    const renderer = renderDisclosure(true);
    const button = renderer.root.findByType("button");
    expect(button.props["aria-expanded"]).toBe(false);
    expect(renderer.root.findAllByType("p")).toHaveLength(0);

    act(() => { button.props.onClick(); });
    expect(renderer.root.findByType("button").props["aria-expanded"]).toBe(true);
    expect(renderer.root.findAllByType("p")).toHaveLength(1);
  });
});
