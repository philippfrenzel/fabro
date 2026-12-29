import { useEffect } from "react";

import { graphStateColors, type GraphStateColors } from "../lib/graph-theme";
import {
  ACTIVE_STAGE_STATES,
  SUCCEEDED_STAGE_STATES,
  aggregateGraphNodeStatus,
  type Stage,
} from "../lib/stage-sidebar";

const HOVER_OPEN_DELAY_MS = 200;

export interface RunGraphNodeHover {
  stage: Stage;
  rect: DOMRect;
}

const NODE_SHAPES = "ellipse, polygon, path";

/** Paints one drawn node, its outline and its label in the colours of a state. */
function paintNode(group: Element, colors: GraphStateColors): void {
  for (const shape of group.querySelectorAll(NODE_SHAPES)) {
    shape.setAttribute("fill", colors.fill);
    shape.setAttribute("stroke", colors.line);
  }
  for (const text of group.querySelectorAll("text")) {
    // A style, because `.graph-svg text` in app.css beats a `fill` attribute.
    text.setAttribute("style", `fill: ${colors.text}`);
  }
}

/**
 * Synchronizes Graphviz SVG markup with imperative DOM annotations, animation
 * nodes, and pointer listeners. Timers and DOM listeners are cleaned up before
 * resubscribe and on unmount.
 */
export function useAnnotatedRunGraphSvg({
  graphSvg,
  innerRef,
  onHoverChange,
  onStageClick,
  stages,
  svgRef,
  terminalOutcome,
}: {
  graphSvg: string | null | undefined;
  innerRef: { current: HTMLDivElement | null };
  onHoverChange: (hover: RunGraphNodeHover | null) => void;
  onStageClick: (stageId: string) => void;
  stages: Stage[];
  svgRef: { current: SVGSVGElement | null };
  terminalOutcome: "succeeded" | "failed" | "dead" | null;
}) {
  useEffect(() => {
    const inner = innerRef.current;
    if (!inner || !graphSvg) return;

    inner.innerHTML = graphSvg;
    const svg = inner.querySelector("svg");
    if (!svg) return;
    svgRef.current = svg;
    // Graphviz output follows the device's colour scheme; here the app's
    // theme decides, and it can differ.
    for (const style of svg.querySelectorAll("style")) style.remove();

    const stageById = new Map<string, Stage>();
    for (const stage of stages) stageById.set(stage.id, stage);

    const aggregated = aggregateGraphNodeStatus(stages);
    const runningDotIds = new Set<string>();
    const failedDotIds = new Set<string>();
    const completedDotIds = new Set<string>();
    const dotIdToStageId = new Map<string, string>();
    for (const [nodeId, { displayStatus, latestStageId }] of aggregated) {
      dotIdToStageId.set(nodeId, latestStageId);
      if (ACTIVE_STAGE_STATES.has(displayStatus)) {
        runningDotIds.add(nodeId);
      } else if (displayStatus === "failed") {
        failedDotIds.add(nodeId);
      } else if (SUCCEEDED_STAGE_STATES.has(displayStatus)) {
        completedDotIds.add(nodeId);
      }
    }

    const ns = "http://www.w3.org/2000/svg";
    let openTimer: ReturnType<typeof setTimeout> | null = null;
    const clearOpenTimer = () => {
      if (openTimer !== null) {
        clearTimeout(openTimer);
        openTimer = null;
      }
    };
    const listeners: Array<{ target: Element; type: string; listener: EventListener }> = [];
    const addListener = (target: Element, type: string, listener: EventListener) => {
      target.addEventListener(type, listener);
      listeners.push({ target, type, listener });
    };

    for (const group of svg.querySelectorAll(".node")) {
      const nodeId = group.querySelector("title")?.textContent?.trim();
      if (!nodeId) continue;

      const stageId = dotIdToStageId.get(nodeId);
      const stage = stageId ? stageById.get(stageId) : undefined;
      if (stageId) {
        (group as SVGElement).style.cursor = "pointer";
        addListener(group, "click", () => onStageClick(stageId));
      }
      if (stage) {
        addListener(group, "mouseenter", () => {
          clearOpenTimer();
          const target = group as SVGGElement;
          openTimer = setTimeout(() => {
            openTimer = null;
            onHoverChange({ stage, rect: target.getBoundingClientRect() });
          }, HOVER_OPEN_DELAY_MS);
        });
        addListener(group, "mouseleave", () => {
          clearOpenTimer();
          onHoverChange(null);
        });
      }

      if (nodeId === "exit" && terminalOutcome) {
        paintNode(group, graphStateColors[terminalOutcome === "succeeded" ? "done" : "failed"]);
      } else if (runningDotIds.has(nodeId)) {
        paintNode(group, graphStateColors.running);
        for (const shape of group.querySelectorAll(NODE_SHAPES)) {
          shape.setAttribute("stroke-width", "2");
          const pulse = document.createElementNS(ns, "animate");
          pulse.setAttribute("attributeName", "stroke-width");
          pulse.setAttribute("values", "2;4.5;2");
          pulse.setAttribute("dur", "1.5s");
          pulse.setAttribute("repeatCount", "indefinite");
          shape.appendChild(pulse);
        }
      } else if (failedDotIds.has(nodeId)) {
        paintNode(group, graphStateColors.failed);
      } else if (completedDotIds.has(nodeId)) {
        paintNode(group, graphStateColors.done);
      }
    }

    return () => {
      clearOpenTimer();
      for (const { target, type, listener } of listeners) {
        target.removeEventListener(type, listener);
      }
      onHoverChange(null);
    };
  }, [graphSvg, innerRef, onHoverChange, onStageClick, stages, svgRef, terminalOutcome]);
}
