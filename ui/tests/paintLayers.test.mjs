import { deepEqual, equal } from "node:assert/strict";
import { test } from "node:test";
import { exportLayers, readPaintedLayers } from "../src/hooks/paintLayers.ts";

const quad = (x) => [[x, 0], [x + 10, 0], [x + 10, 10], [x, 10]];
const wall = (width, extra = {}) => ({ width, opening: false, quads: [quad(0)], ...extra });
const paint = (...walls) => ({ walls, other: 0 });
const hex = ([r, g, b]) => `#${[r, g, b].map((v) => v.toString(16).padStart(2, "0")).join("")}`;
const docOf = (layers) => ({
  kind: "dwg",
  data: {
    path: "a.dwg",
    name: "a.dwg",
    bounds: [0, 0, 100, 100],
    layers: layers.map((layer) => layer.layer),
    totalSegments: 0,
    segments: [],
    labels: [],
    skipped: 0,
    truncated: false,
    missing: [],
    painted: layers.map((layer, index) => ({
      layer: index,
      colour: typeof layer.colour === "string" ? layer.colour : hex(layer.colour),
      quads: layer.polygons,
    })),
  },
});

test("height groups and the old width layer export apart and read back their group, colour and shape", () => {
  const colours = {
    100: "#e11d48",
    200: "#7c3aed",
    "200_H650": "#0ea5e9",
    "200_H900": "#10b981",
    "200_HNA": "#737373",
  };
  const snapshot = paint(
    wall(200, { heightMm: 650, quads: [quad(0)] }),
    wall(200, { heightMm: 900, quads: [quad(20)] }),
    wall(200, { heightMm: null, quads: [quad(40)] }),
    { width: 200, opening: false, quads: [quad(60)], saved: { layer: "QS_TUONG_200", colour: "#ff8800" } },
  );
  const layers = exportLayers(snapshot, colours);
  deepEqual(layers.map((layer) => layer.layer), [
    "QS_TUONG_200_H650",
    "QS_TUONG_200_H900",
    "QS_TUONG_200_HNA",
    "QS_TUONG_200",
  ]);
  deepEqual(layers.map((layer) => hex(layer.colour)), ["#0ea5e9", "#10b981", "#737373", "#ff8800"]);
  deepEqual(layers.map((layer) => layer.polygons), [[quad(0)], [quad(20)], [quad(40)], [quad(60)]]);

  const back = readPaintedLayers(docOf(layers));
  deepEqual(back.walls.map((w) => [w.width, w.heightMm, w.saved.layer, w.saved.colour]), [
    [200, 650, "QS_TUONG_200_H650", "#0ea5e9"],
    [200, 900, "QS_TUONG_200_H900", "#10b981"],
    [200, null, "QS_TUONG_200_HNA", "#737373"],
    [200, undefined, "QS_TUONG_200", "#ff8800"],
  ]);
  deepEqual(back.walls.map((w) => w.quads), [[quad(0)], [quad(20)], [quad(40)], [quad(60)]]);
  equal(back.other, 0);
});

test("a wall and the opening inheriting its height export and read back in one height layer", () => {
  const colours = { 100: "#e11d48", 200: "#7c3aed", "200_H650": "#0ea5e9" };
  const snapshot = paint(
    wall(200, { heightMm: 650, quads: [quad(0)] }),
    wall(200, { opening: true, heightMm: 650, quads: [quad(10)] }),
    wall(200, { opening: true, heightMm: null, quads: [quad(20)] }),
  );
  const layers = exportLayers(snapshot, colours);
  deepEqual(layers.map((layer) => layer.layer), ["QS_TUONG_200_H650", "QS_TUONG_200"]);
  deepEqual(layers.map((layer) => layer.colour), [[14, 165, 233], [124, 58, 237]]);
  deepEqual(layers.map((layer) => hex(layer.colour)), ["#0ea5e9", "#7c3aed"]);
  deepEqual(layers.map((layer) => layer.polygons), [[quad(0), quad(10)], [quad(20)]]);

  const back = readPaintedLayers(docOf(layers));
  deepEqual(back.walls.map((w) => [w.width, w.heightMm, w.saved.layer, w.saved.colour]), [
    [200, 650, "QS_TUONG_200_H650", "#0ea5e9"],
    [200, undefined, "QS_TUONG_200", "#7c3aed"],
  ]);
  deepEqual(back.walls.map((w) => w.quads), [[quad(0), quad(10)], [quad(20)]]);
  equal(back.other, 0);
});

test("an old layer with an RGB suffix keeps its name and colour and reads back as a width group", () => {
  const snapshot = paint({
    width: 200,
    opening: false,
    quads: [quad(0)],
    saved: { layer: "QS_TUONG_200_ff1234", colour: "#ff1234" },
  });
  const layers = exportLayers(snapshot, {});
  deepEqual(layers.map((layer) => layer.layer), ["QS_TUONG_200_ff1234"]);
  deepEqual(layers.map((layer) => hex(layer.colour)), ["#ff1234"]);

  const back = readPaintedLayers(docOf(layers));
  equal(back.walls[0].width, 200);
  equal(back.walls[0].heightMm, undefined);
  equal(back.walls[0].saved.layer, "QS_TUONG_200_ff1234");
  equal(back.walls[0].saved.colour, "#ff1234");
  deepEqual(back.walls[0].quads, [quad(0)]);
});

test("a saved height layer with an RGB suffix still reads back its height", () => {
  const layers = [
    { layer: "QS_TUONG_200_H650_ff1234", colour: "#ff1234", polygons: [quad(0)] },
    { layer: "QS_TUONG_200_HNA_ff1234_", colour: "#ff1234", polygons: [quad(20)] },
  ];
  const back = readPaintedLayers(docOf(layers));
  deepEqual(back.walls.map((w) => [w.width, w.heightMm, w.saved.layer]), [
    [200, 650, "QS_TUONG_200_H650_ff1234"],
    [200, null, "QS_TUONG_200_HNA_ff1234_"],
  ]);
});

test("a new layer colliding with a saved layer of another colour gets the RGB suffix", () => {
  const snapshot = paint(
    { width: 200, opening: false, quads: [quad(0)], saved: { layer: "QS_TUONG_200", colour: "#111111" } },
    wall(200, { quads: [quad(20)] }),
  );
  const layers = exportLayers(snapshot, { 200: "#ff1234" });
  deepEqual(layers.map((layer) => layer.layer), ["QS_TUONG_200", "QS_TUONG_200_ff1234"]);
  deepEqual(layers.map((layer) => hex(layer.colour)), ["#111111", "#ff1234"]);

  const back = readPaintedLayers(docOf(layers));
  deepEqual(back.walls.map((w) => [w.width, w.heightMm, w.saved.layer, w.saved.colour]), [
    [200, undefined, "QS_TUONG_200", "#111111"],
    [200, undefined, "QS_TUONG_200_ff1234", "#ff1234"],
  ]);
});

test("a new height layer colliding with a saved height layer keeps its height through the suffix", () => {
  const snapshot = paint(
    {
      width: 200,
      opening: false,
      quads: [quad(0)],
      heightMm: 650,
      saved: { layer: "QS_TUONG_200_H650", colour: "#111111" },
    },
    wall(200, { heightMm: 650, quads: [quad(20)] }),
  );
  const layers = exportLayers(snapshot, { "200_H650": "#ff1234" });
  deepEqual(layers.map((layer) => layer.layer), ["QS_TUONG_200_H650", "QS_TUONG_200_H650_ff1234"]);
  deepEqual(layers.map((layer) => hex(layer.colour)), ["#111111", "#ff1234"]);

  const back = readPaintedLayers(docOf(layers));
  deepEqual(back.walls.map((w) => [w.width, w.heightMm, w.saved.layer, w.saved.colour]), [
    [200, 650, "QS_TUONG_200_H650", "#111111"],
    [200, 650, "QS_TUONG_200_H650_ff1234", "#ff1234"],
  ]);
});

test("a second collision on the suffixed name appends another underscore", () => {
  const snapshot = paint(
    { width: 200, opening: false, quads: [quad(0)], saved: { layer: "QS_TUONG_200", colour: "#111111" } },
    { width: 200, opening: false, quads: [quad(20)], saved: { layer: "QS_TUONG_200_ff1234", colour: "#222222" } },
    wall(200, { quads: [quad(40)] }),
  );
  const layers = exportLayers(snapshot, { 200: "#ff1234" });
  deepEqual(layers.map((layer) => layer.layer), [
    "QS_TUONG_200",
    "QS_TUONG_200_ff1234",
    "QS_TUONG_200_ff1234_",
  ]);
  const back = readPaintedLayers(docOf(layers));
  deepEqual(back.walls.map((w) => [w.width, w.heightMm, w.saved.layer, w.saved.colour]), [
    [200, undefined, "QS_TUONG_200", "#111111"],
    [200, undefined, "QS_TUONG_200_ff1234", "#222222"],
    [200, undefined, "QS_TUONG_200_ff1234_", "#ff1234"],
  ]);
});

test("an empty snapshot exports no layers and an empty drawing reads back empty", () => {
  deepEqual(exportLayers(paint(), { 100: "#e11d48", 200: "#7c3aed" }), []);
  deepEqual(readPaintedLayers({ kind: "none" }), { walls: [], other: 0 });
  deepEqual(readPaintedLayers(docOf([])), { walls: [], other: 0 });
  const missing = docOf([{ layer: "QS_TUONG_200", colour: "#ff1234", polygons: [] }]);
  deepEqual(readPaintedLayers(missing), { walls: [], other: 0 });
});

test("export uses the displayed colour of each wall", () => {
  const colours = { 100: "#e11d48", 200: "#7c3aed", "200_H650": "#0ea5e9" };
  const snapshot = paint(
    wall(200, { heightMm: 650, quads: [quad(0)] }),
    wall(200, { heightMm: 900, quads: [quad(20)] }),
    wall(200, { opening: true, quads: [quad(40)] }),
    { width: 200, opening: false, quads: [quad(60)], saved: { layer: "QS_TUONG_200", colour: "#ff8800" } },
  );
  const layers = exportLayers(snapshot, colours);
  deepEqual(layers.map((layer) => [layer.layer, hex(layer.colour)]), [
    ["QS_TUONG_200_H650", "#0ea5e9"],
    ["QS_TUONG_200_H900", "#7c3aed"],
    ["QS_TUONG_200_7c3aed", "#7c3aed"],
    ["QS_TUONG_200", "#ff8800"],
  ]);
  deepEqual(layers.map((layer) => layer.polygons), [[quad(0)], [quad(20)], [quad(40)], [quad(60)]]);
});
