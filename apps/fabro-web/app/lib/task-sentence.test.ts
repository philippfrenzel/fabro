import { describe, expect, test } from "bun:test";
import { FailureReason } from "@qltysh/fabro-api-client";

import { stepLabel } from "./step-label";
import { plainAgo, plainDuration, taskSentence } from "./task-sentence";

const NOW = Date.parse("2026-12-29T12:00:00Z");
const ago = (minutes: number) => new Date(NOW - minutes * 60_000).toISOString();

describe("plainDuration", () => {
  test("names the largest whole unit", () => {
    expect(plainDuration(30_000)).toBe("less than a minute");
    expect(plainDuration(60_000)).toBe("1 minute");
    expect(plainDuration(59 * 60_000)).toBe("59 minutes");
    expect(plainDuration(90 * 60_000)).toBe("1 hour");
    expect(plainDuration(50 * 3_600_000)).toBe("2 days");
  });
});

describe("plainAgo", () => {
  test("says nothing without a usable time", () => {
    expect(plainAgo(undefined, NOW)).toBe("");
    expect(plainAgo("soon", NOW)).toBe("");
  });

  test("never lies in the future when clocks differ", () => {
    expect(plainAgo(ago(-5), NOW)).toBe("just now");
    expect(plainAgo(ago(5), NOW)).toBe("5 minutes ago");
  });
});

describe("taskSentence", () => {
  test("says where a task stands", () => {
    expect(taskSentence({ lifecycleStatus: "running", createdAt: ago(9) }, NOW)).toBe("Being worked on for 9 minutes.");
    expect(taskSentence({ lifecycleStatus: "running" }, NOW)).toBe("Being worked on.");
    expect(taskSentence({ lifecycleStatus: "blocked" }, NOW)).toBe("Paused until you answer.");
    expect(taskSentence({ lifecycleStatus: "pending", pendingApproval: true }, NOW)).toBe("Waits for your go-ahead.");
    expect(taskSentence({ lifecycleStatus: "succeeded", lastEventAt: ago(120) }, NOW)).toBe("Finished 2 hours ago.");
  });

  test("a requested stop comes before the recorded state", () => {
    expect(taskSentence({ lifecycleStatus: "running", pendingControl: "cancel" }, NOW)).toBe("Stopping…");
  });

  test("every failure reason has a sentence of its own words", () => {
    for (const failureReason of Object.values(FailureReason)) {
      const sentence = taskSentence({ lifecycleStatus: "failed", failureReason }, NOW);
      expect(sentence).toEndWith(".");
      expect(sentence).not.toContain("_");
    }
    expect(taskSentence({ lifecycleStatus: "failed" }, NOW)).toBe("Something went wrong.");
  });
});

describe("stepLabel", () => {
  test("turns an id into words and leaves words alone", () => {
    expect(stepLabel("run_tests")).toBe("Run tests");
    expect(stepLabel("fix-the-bug")).toBe("Fix the bug");
    expect(stepLabel("Hand over to QA-team")).toBe("Hand over to QA-team");
  });
});
