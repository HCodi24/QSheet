import { equal, notEqual } from "node:assert/strict";
import { test } from "node:test";
import { ensureHeightColours, paintGroupKey, wallPaintColour } from "../src/hooks/paintGroups.ts";
import { appendPaint, hasUnsavedPaint } from "../src/hooks/paintHistory.ts";
import { exportLayers } from "../src/hooks/paintLayers.ts";

const wall = (width, extra = {}) => ({ width, opening: false, quads: [], ...extra });
const paint = (...walls) => ({ walls, other: 0 });
const base = { 100: "#e11d48", 200: "#7c3aed" };
const savedWall = (width, heightMm, colour) => wall(width, {
  heightMm,
  saved: { layer: `QS_TUONG_${width}_H${heightMm}`, colour },
});

test("group keys separate width, height, unknown height, openings and saved walls", () => {
  equal(paintGroupKey(wall(100)), "100");
  equal(paintGroupKey(wall(200)), "200");
  equal(paintGroupKey(wall(200, { heightMm: 650 })), "200_H650");
  equal(paintGroupKey(wall(200, { heightMm: null })), "200_HNA");
  equal(paintGroupKey(wall(200, { heightMm: 0 })), "200_HNA");
  equal(paintGroupKey(wall(200, { opening: true })), "200");
  equal(paintGroupKey(wall(200, { opening: true, heightMm: null })), "200");
  equal(paintGroupKey(wall(200, { opening: true, heightMm: 0 })), "200");
  equal(paintGroupKey(wall(200, { opening: true, heightMm: 650 })), "200_H650");
  equal(paintGroupKey(savedWall(200, 650, "#ff8800")), "200_H650");
});

test("wallPaintColour prefers the saved colour, then the group colour, then the width colour", () => {
  const colours = { ...base, "200_H650": "#0ea5e9", "200_HNA": "#737373" };
  equal(wallPaintColour(savedWall(200, 650, "#ff8800"), colours), "#ff8800");
  equal(wallPaintColour(wall(200, { heightMm: 650 }), colours), "#0ea5e9");
  equal(wallPaintColour(wall(200, { heightMm: null }), colours), "#737373");
  equal(wallPaintColour(wall(200, { opening: true }), colours), "#7c3aed");
  equal(wallPaintColour(wall(200, { opening: true, heightMm: null }), colours), "#7c3aed");
  equal(wallPaintColour(wall(200, { opening: true, heightMm: 650 }), colours), "#0ea5e9");
  equal(wallPaintColour(wall(100), colours), "#e11d48");
  equal(wallPaintColour(wall(200, { heightMm: 700 }), colours), "#7c3aed");
});

test("two heights of the same width get different default colours", () => {
  const colours = ensureHeightColours(base, paint(), paint(
    wall(200, { heightMm: 650 }),
    wall(200, { heightMm: 700 }),
  ));
  notEqual(colours["200_H650"], colours["200_H700"]);
  notEqual(colours["200_H650"], colours["200"]);
  notEqual(colours["200_H700"], colours["200"]);
  equal(colours["100"], base[100]);
  equal(colours["200"], base[200]);
});

test("an unknown height gets a neutral tone distinct from known heights", () => {
  const colours = ensureHeightColours(base, paint(), paint(
    wall(200, { heightMm: 650 }),
    wall(200, { heightMm: null }),
  ));
  const neutral = colours["200_HNA"];
  const [r, g, b] = [1, 3, 5].map((at) => parseInt(neutral.slice(at, at + 2), 16));
  equal(r, g);
  equal(g, b);
  notEqual(neutral, colours["200_H650"]);
});

test("adding a new group keeps the colours already painted", () => {
  const first = ensureHeightColours(base, paint(), paint(wall(200, { heightMm: 650 })));
  const second = ensureHeightColours(
    first,
    paint(wall(200, { heightMm: 650 })),
    paint(wall(200, { heightMm: 700 })),
  );
  equal(second["200_H650"], first["200_H650"]);
  notEqual(second["200_H700"], second["200_H650"]);
});

test("painting further on a saved group reuses the colour saved in the file", () => {
  const previous = paint(savedWall(200, 650, "#ff8800"));
  const colours = ensureHeightColours(base, previous, paint(wall(200, { heightMm: 650 })));
  equal(colours["200_H650"], "#ff8800");
  const more = ensureHeightColours(colours, previous, paint(wall(200, { heightMm: 700 })));
  notEqual(more["200_H700"], "#ff8800");
  equal(more["200_H650"], "#ff8800");
});

test("a colour already handed to a group is kept over another saved colour", () => {
  const assigned = { ...base, "200_H650": "#00aa00" };
  const colours = ensureHeightColours(
    assigned,
    paint(savedWall(200, 650, "#ff8800")),
    paint(wall(200, { heightMm: 650 })),
  );
  equal(colours["200_H650"], "#00aa00");
});

test("width colours 100 and 200 stay editable and are not overwritten", () => {
  const custom = { 100: "#111111", 200: "#222222" };
  const colours = ensureHeightColours(custom, paint(), paint(
    wall(200, { heightMm: 650 }),
    wall(100),
  ));
  equal(colours["100"], "#111111");
  equal(colours["200"], "#222222");
  notEqual(colours["200_H650"], "#222222");
});

test("openings without a height keep the width colour and get no height key", () => {
  const colours = ensureHeightColours(base, paint(), paint(
    wall(200, { opening: true }),
    wall(200, { opening: true, heightMm: null }),
    wall(200, { heightMm: 650 }),
  ));
  equal(colours["200"], base[200]);
  equal(Object.keys(colours).filter((key) => key.startsWith("200_H")).length, 1);
  equal(wallPaintColour(wall(200, { opening: true }), colours), base[200]);
  equal(wallPaintColour(wall(200, { opening: true, heightMm: null }), colours), base[200]);
});

test("an opening with a height shares the wall's height group and colour", () => {
  const wall650 = wall(200, { heightMm: 650 });
  const opening650 = wall(200, { opening: true, heightMm: 650 });
  equal(paintGroupKey(wall650), "200_H650");
  equal(paintGroupKey(opening650), "200_H650");
  const colours = ensureHeightColours(base, paint(), paint(wall650, opening650));
  notEqual(colours["200_H650"], undefined);
  notEqual(colours["200_H650"], base["200"]);
  equal(wallPaintColour(wall650, colours), colours["200_H650"]);
  equal(wallPaintColour(opening650, colours), colours["200_H650"]);
  equal(wallPaintColour(opening650, colours), wallPaintColour(wall650, colours));
});

test("an opening with a height gets the group colour even when it comes first", () => {
  const colours = ensureHeightColours(base, paint(), paint(
    wall(200, { opening: true, heightMm: 650 }),
    wall(200, { heightMm: 650 }),
  ));
  notEqual(colours["200_H650"], undefined);
  equal(wallPaintColour(wall(200, { opening: true, heightMm: 650 }), colours), colours["200_H650"]);
  equal(wallPaintColour(wall(200, { heightMm: 650 }), colours), colours["200_H650"]);
});

test("a wall of unknown height stays distinct from an opening without a height", () => {
  const unknownWall = wall(200, { heightMm: null });
  const plainOpening = wall(200, { opening: true, heightMm: null });
  equal(paintGroupKey(unknownWall), "200_HNA");
  equal(paintGroupKey(plainOpening), "200");
  const colours = ensureHeightColours(base, paint(), paint(unknownWall, plainOpening));
  notEqual(colours["200_HNA"], undefined);
  equal(colours["200"], base["200"]);
  equal(wallPaintColour(unknownWall, colours), colours["200_HNA"]);
  equal(wallPaintColour(plainOpening, colours), base["200"]);
  notEqual(wallPaintColour(unknownWall, colours), wallPaintColour(plainOpening, colours));
});

test("width-only paint keeps the width key and colour for walls and openings", () => {
  const snapshot = paint(
    wall(200),
    wall(200, { opening: true }),
    wall(100),
  );
  equal(paintGroupKey(wall(200)), "200");
  equal(paintGroupKey(wall(200, { opening: true })), "200");
  const colours = ensureHeightColours(base, paint(), snapshot);
  equal(colours, base);
  equal(wallPaintColour(wall(200), colours), base["200"]);
  equal(wallPaintColour(wall(200, { opening: true }), colours), base["200"]);
  equal(wallPaintColour(wall(100), colours), base["100"]);
});

test("a saved opening keeps its own colour and its height group reuses the saved colour", () => {
  const savedOpening = wall(200, {
    opening: true,
    heightMm: 650,
    saved: { layer: "QS_TUONG_200_H650", colour: "#ff8800" },
  });
  equal(wallPaintColour(savedOpening, base), "#ff8800");
  const colours = ensureHeightColours(base, paint(savedOpening), paint(
    wall(200, { heightMm: 650 }),
    wall(200, { opening: true, heightMm: 650 }),
  ));
  equal(colours["200_H650"], "#ff8800");
  equal(wallPaintColour(wall(200, { heightMm: 650 }), colours), "#ff8800");
  equal(wallPaintColour(wall(200, { opening: true, heightMm: 650 }), colours), "#ff8800");
});

test("history notices a colour change of the height group an opening shares with its wall", () => {
  const snapshot = paint(
    wall(200, { heightMm: 650 }),
    wall(200, { opening: true, heightMm: 650 }),
    wall(200, { opening: true }),
  );
  const colours = ensureHeightColours(base, paint(), snapshot);
  const saved = { snapshot, colours };
  const history = { steps: [saved], index: 0, saved };
  equal(hasUnsavedPaint(history), false);
  const recoloured = appendPaint(history, { snapshot, colours: { ...colours, "200_H650": "#000000" } });
  equal(hasUnsavedPaint(recoloured), true);
  const widthChanged = appendPaint(history, { snapshot, colours: { ...colours, "200": "#000000" } });
  equal(hasUnsavedPaint(widthChanged), true);
});

test("export groups an opening with the wall of the same width and height", () => {
  const quad = (x) => [[x, 0], [x + 1, 0], [x + 1, 1], [x, 1]];
  const snapshot = paint(
    wall(200, { heightMm: 650, quads: [quad(0)] }),
    wall(200, { opening: true, heightMm: 650, quads: [quad(2)] }),
    wall(200, { opening: true, quads: [quad(4)] }),
  );
  const colours = ensureHeightColours(base, paint(), snapshot);
  const layers = exportLayers(snapshot, colours);
  const heightLayer = layers.find((layer) => layer.layer === "QS_TUONG_200_H650");
  equal(heightLayer.polygons.length, 2);
  const widthLayer = layers.find((layer) => layer.layer === "QS_TUONG_200");
  equal(widthLayer.polygons.length, 1);
  const rgb = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
  equal(heightLayer.colour.join(","), rgb(colours["200_H650"]).join(","));
  equal(widthLayer.colour.join(","), rgb(base["200"]).join(","));
});

test("history notices a colour change of the displayed height group", () => {
  const snapshot = paint(
    wall(100),
    wall(200, { heightMm: 650 }),
    wall(200, { heightMm: 700 }),
  );
  const colours = ensureHeightColours(base, paint(), snapshot);
  const saved = { snapshot, colours };
  const history = { steps: [saved], index: 0, saved };
  equal(hasUnsavedPaint(history), false);
  const unused = appendPaint(history, { snapshot, colours: { ...colours, "200_H999": "#000000" } });
  equal(hasUnsavedPaint(unused), false);
  const recoloured = appendPaint(history, { snapshot, colours: { ...colours, "200_H650": "#000000" } });
  equal(hasUnsavedPaint(recoloured), true);
  const widthChanged = appendPaint(history, { snapshot, colours: { ...colours, "100": "#000000" } });
  equal(hasUnsavedPaint(widthChanged), true);
});

test("a saved wall keeps its own colour, so recolouring its group is not unsaved paint", () => {
  const snapshot = paint(savedWall(200, 650, "#ff8800"));
  const colours = ensureHeightColours(base, paint(), snapshot);
  const saved = { snapshot, colours };
  const history = { steps: [saved], index: 0, saved };
  equal(hasUnsavedPaint(history), false);
  const recoloured = appendPaint(history, { snapshot, colours: { ...colours, "200_H650": "#000000" } });
  equal(hasUnsavedPaint(recoloured), false);
});
