import type { ActiveDoc, PaintedWall, PaintedWalls, PaintLayerExport } from "../types";
import { paintGroupKey, wallPaintColour } from "./paintGroups.ts";

const PAINT_LAYER = "QS_TUONG_";

/** `QS_TUONG_200`, `QS_TUONG_200_H650`, `QS_TUONG_200_HNA`, each optionally followed by `_<rgb>`. */
const LAYER_NAME = /^QS_TUONG_(\d+)(?:_H(\d+|NA))?(?:_|$)/;

const rgb = (hex: string): [number, number, number] => [
  parseInt(hex.slice(1, 3), 16),
  parseInt(hex.slice(3, 5), 16),
  parseInt(hex.slice(5, 7), 16),
];

function parseLayerName(name: string): { width: number; heightMm?: number | null } {
  const match = LAYER_NAME.exec(name);
  if (!match) return { width: 0 };
  const width = Number(match[1]);
  const height = match[2];
  if (height === undefined) return { width };
  const value = Number(height);
  return { width, heightMm: height === "NA" || !(value > 0) ? null : value };
}

/** The paint layers already saved in the drawing, with their width and height read from the name. */
export function readPaintedLayers(doc: ActiveDoc): PaintedWalls {
  if (doc.kind !== "dwg" || !doc.data.painted?.length) return { walls: [], other: 0 };
  return {
    walls: doc.data.painted.flatMap(({ layer, colour, quads }) => {
      const name = doc.data.layers[layer];
      if (!name || !quads.length) return [];
      const { width, heightMm } = parseLayerName(name);
      const wall: PaintedWall = { width, opening: false, quads, saved: { layer: name, colour } };
      if (heightMm !== undefined) wall.heightMm = heightMm;
      return [wall];
    }),
    other: 0,
  };
}

/** The layers to write for a snapshot: saved walls keep their layer and colour, new ones group by key. */
export function exportLayers(snapshot: PaintedWalls, colours: Record<string, string>): PaintLayerExport[] {
  const layers = new Map<string, PaintLayerExport>();
  const savedColours = new Map(snapshot.walls.flatMap(({ saved }) =>
    saved ? [[saved.layer, saved.colour] as const] : []
  ));
  for (const wall of snapshot.walls) {
    const colour = wallPaintColour(wall, colours);
    let layer = wall.saved?.layer ?? `${PAINT_LAYER}${paintGroupKey(wall)}`;
    if (!wall.saved && savedColours.has(layer) && savedColours.get(layer) !== colour) {
      layer = `${layer}_${colour.slice(1)}`;
      while (savedColours.has(layer) && savedColours.get(layer) !== colour) layer += "_";
    }
    let group = layers.get(layer);
    if (!group) {
      group = { layer, colour: rgb(colour), polygons: [] };
      layers.set(layer, group);
    }
    for (const quad of wall.quads) group.polygons.push(quad);
  }
  return [...layers.values()];
}
