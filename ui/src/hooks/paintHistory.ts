import type { PaintedWalls } from "../types";

export interface PaintHistory {
  steps: PaintedWalls[];
  index: number;
  saved?: { snapshot: PaintedWalls; palette: string };
}

export function appendPaint(history: PaintHistory, next: PaintedWalls): PaintHistory {
  const steps = [...history.steps.slice(0, history.index + 1), next];
  return { ...history, steps, index: steps.length - 1 };
}

export function movePaintHistory(history: PaintHistory, offset: number): PaintHistory {
  const index = history.index + offset;
  return index < 0 || index >= history.steps.length ? history : { ...history, index };
}

export function hasUnsavedPaint(history: PaintHistory, palette: string) {
  const snapshot = history.steps[history.index];
  return snapshot !== (history.saved?.snapshot ?? history.steps[0]) ||
    (!!history.saved && history.saved.palette !== palette && snapshot.walls.some((wall) => !wall.saved));
}
