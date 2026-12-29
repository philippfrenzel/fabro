/**
 * The workflow page's "Stages & skills" section: for people curious what a
 * workflow is built from, the skills its prompts follow (with the stages that
 * use each), then every stage with its agent, prompt file, skills and
 * personas, expandable to the full prompt or script.
 */
import type { WorkflowStage } from "@qltysh/fabro-api-client";

import { Markdown } from "./markdown";
import { Badge } from "./settings-panel";
import { EmptyState, ErrorState, LoadingState } from "./state";
import { useTechnicalDetails } from "../hooks/use-appearance";
import { useWorkflowStages } from "../lib/queries";
import { extractPromptSkills, skillsByStage } from "../lib/workflow-skills";

export function WorkflowStages({ name }: { name: string }) {
  const stagesQuery = useWorkflowStages(name);
  return (
    <section className="space-y-3">
      <h2 className="text-xl/7 font-semibold text-fg">Its steps</h2>
      {stagesQuery.error ? (
        <ErrorState title="Couldn't load the steps" onRetry={() => void stagesQuery.mutate()} />
      ) : stagesQuery.data === undefined ? (
        <LoadingState label="Loading steps…" />
      ) : (
        <StageList stages={stagesQuery.data.data} />
      )}
    </section>
  );
}

export function StageList({ stages }: { stages: WorkflowStage[] }) {
  if (stages.length === 0) {
    return <EmptyState title="No steps" description="This workflow starts and ends without doing anything in between." />;
  }
  const skills = skillsByStage(stages);
  return (
    <div className="space-y-3">
      {skills.length > 0 ? (
        <div className="space-y-1.5">
          <p className="text-sm text-fg-3">Know-how it uses</p>
          <ul className="flex flex-wrap gap-1.5" aria-label="Skills">
            {skills.map((skill) => (
              <li
                key={skill.name}
                title={`Used by ${skill.stages.join(", ")}`}
                className="rounded-full bg-tint-sky px-3 py-1 text-sm text-tint-sky-ink"
              >
                {skill.name}
              </li>
            ))}
          </ul>
        </div>
      ) : null}
      <div className="divide-y divide-line overflow-hidden rounded-xl border border-line bg-panel">
        {stages.map((stage) => (
          <StageRow key={stage.id} stage={stage} />
        ))}
      </div>
    </div>
  );
}

function stageKind(stage: WorkflowStage): string {
  if (stage.shape === "hexagon") return "Asks you";
  if (stage.script) return "Command";
  if (stage.prompt_file?.includes("persona") || stage.class === "specialist") return "Specialist";
  return stage.prompt || stage.prompt_file ? "AI" : "Step";
}

function StageRow({ stage }: { stage: WorkflowStage }) {
  const technical = useTechnicalDetails();
  const { skills, personas } = extractPromptSkills(stage.prompt);
  const body = stage.prompt ?? stage.script;
  const summary = (
    <div className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-1">
      <span className="text-base/6 font-medium text-fg">{stage.label}</span>
      <Badge>{stageKind(stage)}</Badge>
      {technical && stage.agent ? <span className="font-mono text-xs text-fg-3">{stage.agent}</span> : null}
      {technical && stage.prompt_file ? (
        <span className="truncate font-mono text-xs text-fg-muted">{stage.prompt_file}</span>
      ) : null}
      {technical && [...skills, ...personas].length > 0 ? (
        <span className="flex flex-wrap gap-1">
          {skills.map((skill) => (
            <span key={skill} className="rounded-full bg-teal-500/10 px-1.5 font-mono text-xs text-fg-3">
              {skill}
            </span>
          ))}
          {personas.map((persona) => (
            <span key={persona} className="rounded-full bg-overlay-strong px-1.5 font-mono text-xs text-fg-3">
              {persona}
            </span>
          ))}
        </span>
      ) : null}
    </div>
  );
  if (!body) {
    return <div className="px-4 py-3 text-sm">{summary}</div>;
  }
  return (
    <details className="group text-sm">
      <summary className="flex cursor-pointer list-none items-center gap-2 px-4 py-3 transition-colors hover:bg-overlay [&::-webkit-details-marker]:hidden">
        <span aria-hidden="true" className="text-fg-muted transition-transform group-open:rotate-90">
          ›
        </span>
        {summary}
      </summary>
      <div className="max-h-[32rem] overflow-auto border-t border-line bg-panel-alt px-4 py-3">
        {stage.prompt ? (
          <Markdown content={stage.prompt} />
        ) : (
          <pre className="whitespace-pre-wrap font-mono text-xs text-fg-2">{stage.script}</pre>
        )}
      </div>
    </details>
  );
}
