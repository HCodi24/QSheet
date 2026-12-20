import type { PaintedWalls } from "../types";
import { paintGroupKey } from "./paintGroups.ts";

export interface PaintStep {
  snapshot: PaintedWalls;
  colours: Record<string, string>;
}

export interface PaintHistory {
  steps: PaintStep[];
  index: number;
  saved?: PaintStep;
}

export function appendPaint(history: PaintHistory, next: PaintStep): PaintHistory {
  const steps = [...history.steps.slice(0, history.index + 1), next];
  return { ...history, steps, index: steps.length - 1 };
}

export function movePaintHistory(history: PaintHistory, offset: number): PaintHistory {
  const index = history.index + offset;
  return index < 0 || index >= history.steps.length ? history : { ...history, index };
}

export function hasUnsavedPaint(history: PaintHistory) {
  const current = history.steps[history.index];
  const saved = history.saved ?? history.steps[0];
  return current.snapshot !== saved.snapshot ||
    current.snapshot.walls.some((wall) => {
      if (wall.saved) return false;
      const key = paintGroupKey(wall);
      return current.colours[key] !== saved.colours[key];
    });
}
