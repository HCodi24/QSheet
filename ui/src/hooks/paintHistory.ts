import type { PaintedWalls } from "../types";

export interface PaintStep {
  snapshot: PaintedWalls;
  colours: Record<number, string>;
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
    current.snapshot.walls.some((wall) => !wall.saved && current.colours[wall.width] !== saved.colours[wall.width]);
}
