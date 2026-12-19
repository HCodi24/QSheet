import type { PaintedWalls, Spot } from "../types";

type Bounds = [number, number, number, number];
type Polygon = Spot[];
type Cutter = { polygon: Polygon; bounds: Bounds; order: number };
type Index = { bounds: Bounds; entries: Cutter[] } | { bounds: Bounds; children: [Index, Index] };

const EPSILON = 1e-6;

function cross(a: Spot, b: Spot, p: Spot) {
  return (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
}

function area(polygon: Polygon) {
  let twice = 0;
  for (let i = 2; i < polygon.length; i++) {
    twice += cross(polygon[0], polygon[i - 1], polygon[i]);
  }
  return twice / 2;
}

function boundsOf(polygon: Polygon): Bounds {
  return polygon.reduce<Bounds>(
    ([left, bottom, right, top], [x, y]) =>
      [Math.min(left, x), Math.min(bottom, y), Math.max(right, x), Math.max(top, y)],
    [Infinity, Infinity, -Infinity, -Infinity]
  );
}

function intersects(a: Bounds, b: Bounds) {
  return a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
}

// The hatch mesh and saved SOLIDs are convex. Each directed edge peels off one
// convex piece outside the cutter. The final inside piece is the overlap.
function subtract(subject: Polygon, cutter: Polygon): Polygon[] {
  let inside = subject;
  const pieces: Polygon[] = [];
  for (let i = 0; i < cutter.length; i++) {
    const a = cutter[i];
    const b = cutter[(i + 1) % cutter.length];
    const length = Math.hypot(b[0] - a[0], b[1] - a[1]);
    if (length <= EPSILON) continue;
    const inner: Polygon = [];
    const outer: Polygon = [];
    const distance = (p: Spot) => {
      const d = cross(a, b, p) / length;
      return Math.abs(d) <= EPSILON ? 0 : d;
    };
    let previous = inside[inside.length - 1];
    let previousDistance = distance(previous);
    for (const point of inside) {
      const d = distance(point);
      if (d * previousDistance < 0) {
        const t = previousDistance / (previousDistance - d);
        const hit: Spot = [
          previous[0] + t * (point[0] - previous[0]),
          previous[1] + t * (point[1] - previous[1]),
        ];
        inner.push(hit);
        outer.push(hit);
      }
      if (d >= 0) inner.push(point);
      if (d <= 0) outer.push(point);
      previous = point;
      previousDistance = d;
    }
    if (Math.abs(area(inner)) <= EPSILON) return [subject];
    if (Math.abs(area(outer)) > EPSILON) pieces.push(outer);
    inside = inner;
  }
  return pieces;
}

function indexCutters(entries: Cutter[]): Index {
  const bounds = boundsOf(entries.flatMap(({ bounds: [x0, y0, x1, y1] }) => [[x0, y0], [x1, y1]]));
  if (entries.length <= 8) return { bounds, entries };
  const axis = bounds[2] - bounds[0] >= bounds[3] - bounds[1] ? 0 : 1;
  entries.sort((a, b) =>
    a.bounds[axis] + a.bounds[axis + 2] - b.bounds[axis] - b.bounds[axis + 2]
  );
  const middle = Math.floor(entries.length / 2);
  return { bounds, children: [indexCutters(entries.slice(0, middle)), indexCutters(entries.slice(middle))] };
}

function collect(index: Index, bounds: Bounds, after: number, hits: Cutter[]) {
  if (!intersects(index.bounds, bounds)) return;
  if ("children" in index) {
    for (const child of index.children) collect(child, bounds, after, hits);
    return;
  }
  for (const entry of index.entries) {
    if (entry.order > after && intersects(entry.bounds, bounds)) hits.push(entry);
  }
}

export function overlayPaint(previous: PaintedWalls, incoming: PaintedWalls): PaintedWalls {
  const cutters = incoming.walls.flatMap((wall) => wall.quads).flatMap((quad, order) => {
    const signedArea = area(quad);
    if (Math.abs(signedArea) <= EPSILON) return [];
    return [{ polygon: signedArea < 0 ? [...quad].reverse() : quad, bounds: boundsOf(quad), order }];
  });
  if (!cutters.length) return { ...previous, other: incoming.other };
  const index = indexCutters(cutters);
  const visiblePieces = (quad: Polygon, after: number) => {
    const hits: Cutter[] = [];
    collect(index, boundsOf(quad), after, hits);
    let pieces = [quad];
    for (const cutter of hits) {
      pieces = pieces.flatMap((piece) => intersects(boundsOf(piece), cutter.bounds)
        ? subtract(piece, cutter.polygon)
        : [piece]);
      if (!pieces.length) break;
    }
    return pieces;
  };
  let order = 0;
  const walls = [
    ...previous.walls.map((wall) => ({ ...wall, quads: wall.quads.flatMap((quad) => visiblePieces(quad, -1)) })),
    ...incoming.walls.map((wall) => ({
      ...wall,
      quads: wall.quads.flatMap((quad) => {
        const current = order++;
        return Math.abs(area(quad)) > EPSILON ? visiblePieces(quad, current) : [];
      }),
    })),
  ].filter((wall) => wall.quads.length);
  return { walls, other: incoming.other };
}
