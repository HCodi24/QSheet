import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { exportPaintedDwg, paintDwgWalls, pickDwgSymbol, saveFileCopy } from "../api";
import type { ActiveDoc, PaintedWalls, PaintLayerExport, PaintSymbol, Spot } from "../types";
import { normalizePath } from "./document-tabs/types";
import { overlayPaint } from "./paintGeometry";
import { appendPaint, hasUnsavedPaint, movePaintHistory, type PaintHistory } from "./paintHistory";

const EMPTY_SYMBOLS: PaintSymbol[] = [];
const EMPTY_PAINT: PaintedWalls = { walls: [], other: 0 };
const DEFAULT_COLOURS: Record<number, string> = { 100: "#e11d48", 200: "#7c3aed" };

const rgb = (hex: string): [number, number, number] => [
  parseInt(hex.slice(1, 3), 16),
  parseInt(hex.slice(3, 5), 16),
  parseInt(hex.slice(5, 7), 16),
];

function exportLayers(snapshot: PaintedWalls, colours: Record<number, string>): PaintLayerExport[] {
  const layers = new Map<string, PaintLayerExport>();
  const savedColours = new Map(snapshot.walls.flatMap(({ saved }) =>
    saved ? [[saved.layer, saved.colour] as const] : []
  ));
  for (const wall of snapshot.walls) {
    const colour = wall.saved?.colour ?? colours[wall.width];
    let layer = wall.saved?.layer ?? `QS_TUONG_${wall.width}`;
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

/** Wall colouring: the symbols and colours chosen, and what is painted on each drawing. */
export function usePaint(
  doc: ActiveDoc,
  region: Spot[],
  reload: (path: string) => Promise<void>,
  onStartPicking?: () => void,
  onPainted?: () => void
) {
  const [symbolsByPath, setSymbolsByPath] = useState<Record<string, PaintSymbol[]>>({});
  const [coloursByPath, setColoursByPath] = useState<Record<string, Record<number, string>>>({});
  const [histories, setHistories] = useState<Record<string, PaintHistory>>({});
  const inFlight = useRef(false);
  const [picking, setPicking] = useState(false);
  const [visible, setVisible] = useState(true);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const path = doc.kind === "dwg" ? doc.data.path : null;
  const pathKey = path ? normalizePath(path) : null;
  const colours = (pathKey && coloursByPath[pathKey]) || DEFAULT_COLOURS;
  const symbols = pathKey ? symbolsByPath[pathKey] ?? EMPTY_SYMBOLS : EMPTY_SYMBOLS;
  const base = useMemo<PaintedWalls>(() => {
    if (doc.kind !== "dwg" || !doc.data.painted?.length) return EMPTY_PAINT;
    return {
      walls: doc.data.painted.flatMap(({ layer, colour, quads }) => {
        const name = doc.data.layers[layer];
        return name && quads.length ? [{
          width: Number(/^QS_TUONG_(\d+)/.exec(name)?.[1] ?? 0),
          opening: false,
          quads,
          saved: { layer: name, colour },
        }] : [];
      }),
      other: 0,
    };
  }, [doc]);
  const history = pathKey ? histories[pathKey] : undefined;
  const snapshot = history?.steps[history.index] ?? base;
  const result = history || base.walls.length ? snapshot : null;
  const palette = `${colours[100]}/${colours[200]}`;
  const dirty = !!history && hasUnsavedPaint(history, palette);
  const canUndo = !!history && history.index > 0;
  const canRedo = !!history && history.index + 1 < history.steps.length;

  function record(next: PaintedWalls) {
    if (!pathKey) return;
    setHistories((all) => {
      const current = all[pathKey] ?? { steps: [base], index: 0 };
      return { ...all, [pathKey]: appendPaint(current, next) };
    });
  }

  function moveHistory(offset: number) {
    if (!pathKey || inFlight.current) return;
    setHistories((all) => {
      const current = all[pathKey];
      if (!current) return all;
      const next = movePaintHistory(current, offset);
      return next === current ? all : { ...all, [pathKey]: next };
    });
    setVisible(true);
  }

  const cancelPicking = useCallback(() => setPicking(false), []);

  useEffect(() => {
    setPicking(false);
    setMessage(null);
  }, [pathKey]);

  useEffect(() => {
    if (!message) return;
    const timer = window.setTimeout(() => setMessage(null), 6000);
    return () => window.clearTimeout(timer);
  }, [message]);

  useEffect(() => {
    if (!picking) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setPicking(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [picking]);

  async function run(task: () => Promise<void>) {
    if (inFlight.current) return;
    inFlight.current = true;
    setBusy(true);
    setMessage(null);
    try {
      await task();
    } catch (error) {
      setMessage(String(error));
    } finally {
      inFlight.current = false;
      setBusy(false);
    }
  }

  return {
    symbols,
    colours,
    result,
    dirty,
    canUndo,
    canRedo,
    undo: () => moveHistory(-1),
    redo: () => moveHistory(1),
    picking,
    visible,
    busy,
    message,
    setVisible,
    cancelPicking,
    togglePicking: () => {
      if (!picking) onStartPicking?.();
      setPicking((on) => !on);
    },
    setColour: (width: number, colour: string) => {
      if (pathKey && !inFlight.current) {
        setColoursByPath((all) => ({ ...all, [pathKey]: { ...(all[pathKey] ?? DEFAULT_COLOURS), [width]: colour } }));
      }
    },
    removeSymbol: (at: number) => {
      if (!pathKey) return;
      setSymbolsByPath((all) => ({
        ...all,
        [pathKey]: (all[pathKey] ?? []).filter((_, i) => i !== at),
      }));
    },
    pickAt: (point: Spot) =>
      run(async () => {
        if (!path || !pathKey) return;
        const found = await pickDwgSymbol(path, point);
        if (!found) {
          setMessage("Chỗ vừa bấm không có mảng gạch. Hãy bấm vào giữa nét gạch của tường.");
          return;
        }
        setSymbolsByPath((all) => {
          const current = all[pathKey] ?? [];
          if (current.some((s) => s.layer === found.layer && s.pattern === found.pattern)) {
            return all;
          }
          return { ...all, [pathKey]: [...current, found] };
        });
        setPicking(false);
      }),
    paintRegion: () =>
      run(async () => {
        if (doc.kind !== "dwg" || !pathKey || region.length < 3) return;
        const [minX, minY, maxX, maxY] = doc.data.bounds;
        const polygon = region.map(([fx, fy]): Spot => [
          minX + fx * Math.max(1e-3, maxX - minX),
          maxY - fy * Math.max(1e-3, maxY - minY),
        ]);
        const painted = await paintDwgWalls(doc.data.path, polygon, symbols);
        if (painted.walls.length) {
          record(overlayPaint(snapshot, painted));
        } else {
          setMessage(painted.other
            ? `Không tô được. Có ${painted.other} mảng có bề rộng khác.`
            : "Không tìm thấy mảng tường trong vùng này.");
        }
        setVisible(true);
        onPainted?.();
      }),
    clear: () => {
      if (!inFlight.current && snapshot.walls.length) record(EMPTY_PAINT);
    },
    /** "Lưu" for whatever is open: the colouring if there is any, else a copy of the file. */
    save: (asNew = false) => {
      if (busy || doc.kind === "none") return;
      return run(async () => {
        if (!asNew && !dirty) return setMessage("Không có thay đổi mới để lưu.");
        const file = doc.kind === "dwg" ? doc.data.path : doc.info.path;
        if (!path || !pathKey || !result) {
          const output = await saveFileCopy(file);
          if (!output) return;
          return setMessage(`Đã lưu vào ${output}`);
        }
        const saved = await exportPaintedDwg(path, exportLayers(result, colours), asNew);
        if (!saved) return;
        if (!asNew) {
          setHistories((all) => {
            const current = all[pathKey] ?? { steps: [base], index: 0 };
            return { ...all, [pathKey]: { ...current, saved: { snapshot, palette } } };
          });
        }
        await reload(saved.output);
        setMessage(`Đã lưu vào ${saved.output}`);
      });
    },
  };
}

export type Paint = ReturnType<typeof usePaint>;
