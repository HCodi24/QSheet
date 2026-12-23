import type { PaintedWall, PaintedWalls } from "../types";

/** The colours a width-only paint starts with; the window may change 100 and 200. */
export const DEFAULT_COLOURS: Record<string, string> = { "100": "#e11d48", "200": "#7c3aed" };

/** Distinct colours handed to the height groups of one drawing, in the order they appear. */
const HEIGHT_PALETTE = [
  "#0ea5e9", "#10b981", "#f59e0b", "#ec4899",
  "#14b8a6", "#8b5cf6", "#ef4444", "#3b82f6",
  "#84cc16", "#f97316", "#06b6d4", "#a855f7",
  "#eab308", "#22c55e", "#d946ef", "#6366f1",
];

/**
 * The group a wall is coloured by: its width alone for a width-only paint or an opening without a
 * height, `200_H650` for a known height (walls and openings alike), `200_HNA` when no label gives a
 * wall a height: it runs full height, and takes its width's colour.
 */
export function paintGroupKey(wall: PaintedWall): string {
  const width = String(wall.width);
  if (wall.heightMm === undefined) return width;
  const height = wall.heightMm;
  if (typeof height === "number" && Number.isFinite(height) && height > 0) {
    return `${width}_H${height}`;
  }
  return wall.opening ? width : `${width}_HNA`;
}

/** The colour a wall is drawn in: its saved colour first, then its group's, then its width's. */
export function wallPaintColour(wall: PaintedWall, colours: Record<string, string>): string {
  if (wall.saved?.colour) return wall.saved.colour;
  const width = String(wall.width);
  return colours[paintGroupKey(wall)] ?? colours[width] ?? DEFAULT_COLOURS[width] ?? "#737373";
}

/**
 * Gives every height group in `incoming` a colour of its own, keeping the colours already handed
 * out and preferring the colour a saved wall of the same group carries in the file.
 */
export function ensureHeightColours(
  colours: Record<string, string>,
  previous: PaintedWalls,
  incoming: PaintedWalls,
): Record<string, string> {
  const saved = new Map<string, string>();
  for (const wall of [...previous.walls, ...incoming.walls]) {
    if (!wall.saved?.colour) continue;
    const key = paintGroupKey(wall);
    if (!saved.has(key)) saved.set(key, wall.saved.colour);
  }
  const used = new Set(Object.values(colours).map((colour) => colour.toLowerCase()));
  for (const colour of saved.values()) used.add(colour.toLowerCase());
  let next: Record<string, string> | null = null;
  for (const wall of incoming.walls) {
    const key = paintGroupKey(wall);
    if (!key.includes("_H") || key.endsWith("_HNA") || (next ?? colours)[key] !== undefined) continue;
    const colour = saved.get(key) ?? pickColour(used);
    next ??= { ...colours };
    next[key] = colour;
    used.add(colour.toLowerCase());
  }
  return next ?? colours;
}

function pickColour(used: Set<string>): string {
  for (const colour of HEIGHT_PALETTE) {
    if (!used.has(colour)) return colour;
  }
  for (let step = 0; step < 360; step++) {
    const colour = hslToHex((step * 137.508) % 360, 62, 46);
    if (!used.has(colour)) return colour;
  }
  return HEIGHT_PALETTE[0];
}

function hslToHex(h: number, s: number, l: number): string {
  const a = (s / 100) * Math.min(l / 100, 1 - l / 100);
  const channel = (n: number) => {
    const k = (n + h / 30) % 12;
    const value = l / 100 - a * Math.max(-1, Math.min(k - 3, 9 - k, 1));
    return Math.round(255 * value).toString(16).padStart(2, "0");
  };
  return `#${channel(0)}${channel(8)}${channel(4)}`;
}
