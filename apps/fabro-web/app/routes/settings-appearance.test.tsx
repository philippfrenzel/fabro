import { afterEach, beforeEach, describe, expect, test } from "bun:test";
import TestRenderer, { act } from "react-test-renderer";

import { ToggleSwitch } from "../components/toggle-switch";
import { loadTechnicalDetails, loadThemeChoice } from "../lib/appearance";
import { setupReactTestEnv } from "../lib/test-utils";
import SettingsAppearance from "./settings-appearance";

let renderer: TestRenderer.ReactTestRenderer;
let teardown: () => void;

const chosen = () =>
  renderer.root.findAllByType("input").filter((node) => node.props.checked).map((node) => node.props.value);

beforeEach(() => {
  teardown = setupReactTestEnv();
  act(() => {
    renderer = TestRenderer.create(<SettingsAppearance />);
  });
});
afterEach(() => {
  act(() => renderer.unmount());
  teardown();
});

describe("SettingsAppearance", () => {
  test("follows the device until a theme is chosen, then keeps that choice", () => {
    expect(chosen()).toEqual(["system"]);
    act(() => renderer.root.findByProps({ value: "light", name: "theme" }).props.onChange());
    expect(chosen()).toEqual(["light"]);
    expect(loadThemeChoice()).toBe("light");
  });

  test("technical details are off until someone turns them on", () => {
    const toggle = () => renderer.root.findByType(ToggleSwitch);
    expect(toggle().props.checked).toBe(false);
    act(() => toggle().props.onChange(true));
    expect(toggle().props.checked).toBe(true);
    expect(loadTechnicalDetails()).toBe(true);
  });
});
