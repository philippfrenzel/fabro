import { afterEach, beforeEach, describe, expect, mock, test } from "bun:test";
import TestRenderer, { act } from "react-test-renderer";
import { MemoryRouter } from "react-router";
import { QuestionType } from "@qltysh/fabro-api-client";

import { setupReactTestEnv } from "../lib/test-utils";

const answers: unknown[] = [];
let fail = false;
const approveRun = mock((_id: string) => Promise.resolve());

mock.module("../lib/mutations", () => ({
  useSubmitInterviewAnswer: () => ({
    isMutating: false,
    trigger:    async (arg: unknown) => {
      if (fail) throw new Error("offline");
      answers.push(arg);
    },
  }),
}));
mock.module("../lib/run-actions", () => ({ approveRun, mapError: () => "Couldn't start the task." }));

const { ToastProvider } = await import("./toast");
const { WaitingTask } = await import("./waiting-task");
type WaitingRun = import("./waiting-task").WaitingRun;

const QUESTION = {
  id:             "q-1",
  text:           "Send the mail?",
  stage:          "gate",
  question_type:  QuestionType.YES_NO,
  options:        [],
  allow_freeform: false,
};

let renderer: TestRenderer.ReactTestRenderer;
let teardown: () => void;

function show(run: Partial<WaitingRun>, linked = false) {
  act(() => {
    renderer = TestRenderer.create(
      <MemoryRouter>
        <ToastProvider>
          <WaitingTask run={{ id: "run-1", title: "Newsletter", ...run }} linked={linked} />
        </ToastProvider>
      </MemoryRouter>,
    );
  });
}

const text = () => JSON.stringify(renderer.toJSON());
const button = (label: string) =>
  renderer.root.findAllByType("button").find((node) => node.children.some((child) => typeof child === "string" && child.includes(label)));

beforeEach(() => {
  teardown = setupReactTestEnv();
  answers.length = 0;
  fail = false;
  approveRun.mockClear();
});
afterEach(() => {
  act(() => renderer.unmount());
  teardown();
});

describe("WaitingTask", () => {
  test("answers in place and takes no second answer to the same question", async () => {
    show({ currentQuestion: QUESTION });
    expect(text()).toContain("Send the mail?");
    await act(async () => button("Yes")!.props.onClick());

    expect(answers).toEqual([{ questionId: "q-1", answer: { kind: "yes" } }]);
    expect(text()).toContain("Your answer is on its way.");
    expect(button("Yes")).toBeUndefined();
  });

  test("keeps the answers when sending fails", async () => {
    fail = true;
    show({ currentQuestion: QUESTION });
    await act(async () => button("Yes")!.props.onClick());

    expect(button("Yes")).toBeDefined();
    expect(renderer.root.findAllByProps({ role: "alert" }).length).toBeGreaterThan(0);
  });

  test("lets a task start that waits for a go-ahead", async () => {
    show({ pendingApproval: true });
    expect(text()).toContain("May Fabro start on this task?");
    await act(async () => button("Yes, start")!.props.onClick());
    expect(approveRun).toHaveBeenCalledWith("run-1");
  });

  test("links to the task where its question can't be answered here", () => {
    show({}, true);
    expect(text()).toContain("Fabro has a question for you");
    expect(text()).toContain("Open the task");
    expect(text()).toContain("Newsletter");
  });
});
