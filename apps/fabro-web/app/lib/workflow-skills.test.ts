import { describe, expect, test } from "bun:test";

import { extractPromptSkills, skillsByStage } from "./workflow-skills";

describe("extractPromptSkills", () => {
  test("finds skill paths, superpowers references and bold skill names", () => {
    const prompt = [
      "Read `~/.agent-skills/skills/using-agent-skills/SKILL.md` first.",
      "Follow **every** skill listed there — always **incremental-implementation** and **test-driven-development**.",
      "Follow the skill **brainstorming**.",
      "When a skill points to `superpowers:writing-plans`, read it.",
      "- **feature** — the human has approved the spec",
      "**This stage runs unattended** and uses skills.",
    ].join("\n");

    expect(extractPromptSkills(prompt).skills).toEqual([
      "using-agent-skills",
      "incremental-implementation",
      "test-driven-development",
      "brainstorming",
      "writing-plans",
    ]);
  });

  test("ignores the <skill-name> placeholder and finds persona files", () => {
    const prompt =
      "Skills are at `skills/<skill-name>/SKILL.md`. Act as `~/.agent-skills/agents/code-reviewer.md`.";

    expect(extractPromptSkills(prompt)).toEqual({ skills: [], personas: ["code-reviewer"] });
  });

  test("returns nothing for a stage without a prompt", () => {
    expect(extractPromptSkills(undefined)).toEqual({ skills: [], personas: [] });
  });
});

describe("skillsByStage", () => {
  test("lists each skill once with every stage that uses it", () => {
    expect(
      skillsByStage([
        { label: "Build", prompt: "always **test-driven-development** skill" },
        { label: "Fix", prompt: "skill **test-driven-development** and **doubt-driven-development**" },
        { label: "Gate" },
      ]),
    ).toEqual([
      { name: "test-driven-development", stages: ["Build", "Fix"] },
      { name: "doubt-driven-development", stages: ["Fix"] },
    ]);
  });
});
