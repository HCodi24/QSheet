import { deepEqual, equal } from "node:assert/strict";
import { test } from "node:test";
import { overlayPaint } from "../src/hooks/paintGeometry.ts";
import { appendPaint, hasUnsavedPaint, movePaintHistory } from "../src/hooks/paintHistory.ts";

const rectangle = (x0, y0, x1, y1) => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
const wall = (width, ...quads) => ({ width, opening: false, quads });
const paint = (...walls) => ({ walls, other: 0 });
const area = (wall) => wall.quads.reduce((sum, quad) => sum + Math.abs(
  quad.reduce((twice, [x, y], i) => {
    const [nextX, nextY] = quad[(i + 1) % quad.length];
    return twice + x * nextY - y * nextX;
  }, 0)
) / 2, 0);

test("separate and edge-touching regions keep both paint results", () => {
  const a = wall(100, rectangle(0, 0, 100, 100));
  const b = wall(200, rectangle(100, 0, 300, 100));
  const c = wall(200, rectangle(0, 300, 200, 400));
  deepEqual(overlayPaint(paint(a), paint(b, c)), paint(a, b, c));
});

test("new paint replaces the intersection and leaves the saved layer colour outside it", () => {
  const a = {
    ...wall(100, rectangle(0, 0, 100, 100)),
    saved: { layer: "QS_TUONG_100", colour: "#ff1234" },
  };
  const b = wall(200, rectangle(25, 25, 75, 75).reverse());
  const before = paint(a);
  const after = overlayPaint(before, paint(b));
  deepEqual(after.walls.map(area), [7500, 2500]);
  deepEqual(after.walls[0].saved, a.saved);
  deepEqual(before, paint(a));
});

test("a repeated hatch produces no duplicate paint, including within one pass", () => {
  const quad = rectangle(0, 0, 100, 100);
  const previous = paint(wall(100, quad));
  const latest = wall(200, quad);
  deepEqual(overlayPaint(previous, paint(wall(100, quad), latest)), paint(latest));
});

test("a diagonal cut over the spatial index preserves the union area", () => {
  const squares = Array.from({ length: 16 }, (_, i) => rectangle(i * 10, 0, (i + 1) * 10, 10));
  const diamond = [[70, 5], [80, -5], [90, 5], [80, 15]];
  const result = overlayPaint(paint(wall(100, diamond)), paint(wall(200, ...squares)));
  deepEqual(result.walls.map(area), [50, 1600]);
  equal(area(wall(100, ...result.walls[0].quads.filter((quad) => quad.every(([, y]) => y <= 0)))), 25);
});

test("undo restores the previous paint, redo restores the saved state, and new paint drops redo", () => {
  const a = paint(wall(100, rectangle(0, 0, 100, 100)));
  const b = overlayPaint(a, paint(wall(200, rectangle(50, 0, 200, 100))));
  const colours = { 100: "red", 200: "blue" };
  const step = (snapshot) => ({ snapshot, colours });
  const started = { steps: [step(paint())], index: 0 };
  const bStep = step(b);
  const history = {
    ...appendPaint(appendPaint(started, step(a)), bStep),
    saved: bStep,
  };
  const undone = movePaintHistory(history, -1);
  equal(undone.steps[undone.index].snapshot, a);
  equal(hasUnsavedPaint(undone), true);
  const redone = movePaintHistory(undone, 1);
  equal(redone.steps[redone.index].snapshot, b);
  equal(hasUnsavedPaint(redone), false);
  const cleared = appendPaint(undone, step(paint()));
  equal(movePaintHistory(cleared, 1), cleared);
  equal(hasUnsavedPaint(cleared), true);
  const restored = movePaintHistory(cleared, -1);
  equal(restored.steps[restored.index].snapshot, a);
});

test("recolouring existing session paint is undoable without repainting its geometry", () => {
  const snapshot = paint(wall(100, rectangle(0, 0, 100, 100)));
  const saved = { snapshot, colours: { 100: "red", 200: "blue" } };
  const history = { steps: [saved], index: 0, saved };
  const unused = appendPaint(history, { snapshot, colours: { 100: "red", 200: "purple" } });
  equal(hasUnsavedPaint(unused), false);
  const recoloured = appendPaint(history, { snapshot, colours: { 100: "green", 200: "blue" } });
  equal(hasUnsavedPaint(recoloured), true);
  const undone = movePaintHistory(recoloured, -1);
  equal(undone.steps[undone.index].colours[100], "red");
  equal(hasUnsavedPaint(undone), false);
  const redone = movePaintHistory(undone, 1);
  equal(redone.steps[redone.index].colours[100], "green");
  equal(redone.steps[redone.index].snapshot, snapshot);
});
