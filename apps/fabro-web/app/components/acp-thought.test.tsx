import { describe, expect, test } from "bun:test";
import TestRenderer, { act } from "react-test-renderer";

import { AcpThought } from "./acp-thought";
import { textContent } from "../lib/test-utils";

describe("AcpThought", () => {
  test("keeps the thought text out of the page until the user expands it", () => {
    (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
    let renderer!: TestRenderer.ReactTestRenderer;
    act(() => {
      renderer = TestRenderer.create(<AcpThought text="secret chain of thought" />);
    });
    const button = renderer.root.findByType("button");

    expect(textContent(renderer.root)).not.toContain("secret chain of thought");
    expect(button.props["aria-expanded"]).toBe(false);

    act(() => button.props.onClick());

    expect(textContent(renderer.root)).toContain("secret chain of thought");
    expect(renderer.root.findByType("button").props["aria-expanded"]).toBe(true);

    act(() => renderer.root.findByType("button").props.onClick());

    expect(textContent(renderer.root)).not.toContain("secret chain of thought");
  });
});
