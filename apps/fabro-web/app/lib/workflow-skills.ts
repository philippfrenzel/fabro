/**
 * Finds the skills and personas a workflow stage's prompt asks the agent to
 * follow, so the workflow page can list them for people who want to know what
 * a workflow is built from.
 *
 * Prompts name skills by convention, not by a schema, so this reads the forms
 * the checked-in workflows use:
 * - a skill file path: `skills/<name>/SKILL.md`
 * - a superpowers reference: `superpowers:<name>`
 * - a bold kebab-case name on a line that talks about skills
 *   (`always **test-driven-development**`), or a bold name right after the
 *   word "skill" (`Follow the skill **brainstorming**`)
 * - a persona file: `agents/<name>.md`
 */

const NAME = "[a-z][a-z0-9]*(?:-[a-z0-9]+)*";
const SKILL_PATH_RE = new RegExp(`skills/(${NAME})/SKILL\\.md`, "g");
const SUPERPOWERS_RE = new RegExp(`superpowers:(${NAME})`, "g");
const BOLD_RE = new RegExp(`(skills?\\s+)?\\*\\*(${NAME})\\*\\*`, "gi");
const PERSONA_RE = new RegExp(`agents/(${NAME})\\.md`, "g");

export interface PromptSkills {
  /** Skill names, in order of first mention. */
  skills: string[];
  /** Persona names, in order of first mention. */
  personas: string[];
}

/** The skills and personas a prompt names, each once. */
export function extractPromptSkills(prompt: string | undefined | null): PromptSkills {
  if (!prompt) return { skills: [], personas: [] };
  const skills = new Set<string>();
  for (const line of prompt.split("\n")) {
    for (const match of line.matchAll(SKILL_PATH_RE)) skills.add(match[1]!);
    for (const match of line.matchAll(SUPERPOWERS_RE)) skills.add(match[1]!);
    if (!/skill/i.test(line)) continue;
    for (const match of line.matchAll(BOLD_RE)) {
      const name = match[2]!;
      // Lower-case only: bold capitalised words are emphasis, not skill names.
      if (name !== name.toLowerCase()) continue;
      if (name.includes("-") || match[1]) skills.add(name);
    }
  }
  const personas = new Set<string>();
  for (const match of prompt.matchAll(PERSONA_RE)) personas.add(match[1]!);
  return { skills: [...skills], personas: [...personas] };
}

/** Each skill a workflow uses, with the labels of the stages that use it. */
export function skillsByStage(
  stages: readonly { label: string; prompt?: string | null }[],
): { name: string; stages: string[] }[] {
  const byName = new Map<string, string[]>();
  for (const stage of stages) {
    for (const name of extractPromptSkills(stage.prompt).skills) {
      const users = byName.get(name) ?? [];
      if (!users.includes(stage.label)) users.push(stage.label);
      byName.set(name, users);
    }
  }
  return [...byName].map(([name, users]) => ({ name, stages: users }));
}
