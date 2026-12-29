import { describe, expect, test } from "bun:test";

import { isScheduleExpression, scheduleText } from "./schedule-text";

describe("scheduleText", () => {
  test.each([
    ["* * * * *", "Every minute"],
    ["0 * * * *", "Every hour"],
    ["*/15 * * * *", "Every 15 minutes"],
    ["5 * * * *", "Every hour at 5 past"],
    ["0 9 * * *", "Every day at 9:00 UTC"],
    ["5 0 * * *", "Every day at 0:05 UTC"],
    ["30 7 * * 1-5", "Weekdays at 7:30 UTC"],
    ["0 8 * * 1", "Mondays at 8:00 UTC"],
    ["0 8 * * 1,4", "Mondays, Thursdays at 8:00 UTC"],
    ["0 8 * * 7", "Sundays at 8:00 UTC"],
    ["0 11 1 * *", "Day 1 of every month at 11:00 UTC"],
  ])("%s", (expression, words) => {
    expect(scheduleText(expression)).toBe(words);
  });

  // Wrong words would be worse than none.
  test.each(["*/7 * * * *", "0 9 1 * 1", "0 9 * 6 *", "0 9-17 * * *", "0 9 * * 2-4", "0 24 * * *", "0 9 0 * *", "soon"])(
    "%s stays as written",
    (expression) => {
      expect(scheduleText(` ${expression} `)).toBe(expression);
    },
  );
});

test("isScheduleExpression asks for five fields", () => {
  expect(isScheduleExpression("0 9 * * MON-FRI")).toBe(true);
  expect(isScheduleExpression("0 9 * *")).toBe(false);
  expect(isScheduleExpression("every day at 9 o'clock")).toBe(false);
});
