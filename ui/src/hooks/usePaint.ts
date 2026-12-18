import { useCallback, useEffect, useState } from "react";
import { exportPaintedDwg, paintDwgWalls, pickDwgSymbol, saveFileCopy } from "../api";
import type { ActiveDoc, PaintedWalls, PaintSymbol, Spot } from "../types";
import { normalizePath } from "./document-tabs/types";

interface Result extends PaintedWalls {
  /** What was painted, so the saved file matches what is on screen. */
  polygon: Spot[];
  symbols: PaintSymbol[];
}

const EMPTY_SYMBOLS: PaintSymbol[] = [];

const rgb = (hex: string): [number, number, number] => [
  parseInt(hex.slice(1, 3), 16),
  parseInt(hex.slice(3, 5), 16),
  parseInt(hex.slice(5, 7), 16),
];

/** Wall colouring: the symbols and colours chosen, and what is painted on each drawing. */
export function usePaint(
  doc: ActiveDoc,
  region: Spot[],
  reload: (path: string) => Promise<void>,
  onStartPicking?: () => void
) {
  const [symbolsByPath, setSymbolsByPath] = useState<Record<string, PaintSymbol[]>>({});
  const [colours, setColours] = useState<Record<number, string>>({ 100: "#e11d48", 200: "#7c3aed" });
  const [results, setResults] = useState<Record<string, Result>>({});
  // Where each drawing was last saved, so "Lưu" goes there without asking again.
  const [savedTo, setSavedTo] = useState<Record<string, string>>({});
  const [picking, setPicking] = useState(false);
  const [visible, setVisible] = useState(true);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const path = doc.kind === "dwg" ? doc.data.path : null;
  const pathKey = path ? normalizePath(path) : null;
  const symbols = pathKey ? symbolsByPath[pathKey] ?? EMPTY_SYMBOLS : EMPTY_SYMBOLS;
  const result = pathKey ? results[pathKey] ?? null : null;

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
    setBusy(true);
    setMessage(null);
    try {
      await task();
    } catch (error) {
      setMessage(String(error));
    } finally {
      setBusy(false);
    }
  }

  return {
    symbols,
    colours,
    result,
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
    setColour: (width: number, colour: string) => setColours((all) => ({ ...all, [width]: colour })),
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
        setResults((all) => ({ ...all, [pathKey]: { ...painted, polygon, symbols } }));
        setVisible(true);
      }),
    clear: () => {
      if (pathKey) setResults(({ [pathKey]: _, ...rest }) => rest);
    },
    /** "Lưu" for whatever is open: the colouring if there is any, else a copy of the file. */
    save: (asNew = false) => {
      if (busy || doc.kind === "none") return;
      return run(async () => {
        const file = doc.kind === "dwg" ? doc.data.path : doc.info.path;
        const fileKey = normalizePath(file);
        if (!path || !pathKey || !result?.walls.length) {
          const changedElsewhere = savedTo[fileKey] || (doc.kind === "dwg" && doc.data.painted?.length);
          // Copying the source over an earlier save would throw away what was saved there.
          if (!asNew && changedElsewhere) return setMessage("Không có thay đổi mới để lưu.");
          const output = await saveFileCopy(file);
          if (!output) return;
          setSavedTo((all) => ({ ...all, [fileKey]: output }));
          return setMessage(`Đã lưu vào ${output}`);
        }
        // A painted drawing is saved over itself; an original only ever into another file.
        const painted = doc.kind === "dwg" && !!doc.data.painted?.length;
        const target = asNew ? undefined : painted ? path : savedTo[pathKey];
        const saved = await exportPaintedDwg(
          path,
          result.polygon,
          result.symbols,
          [rgb(colours[100]), rgb(colours[200])],
          target
        );
        if (!saved) return;
        setSavedTo((all) => ({ ...all, [pathKey]: saved.output }));
        await reload(saved.output);
        setMessage(`Đã lưu ${saved.walls} mảng tường vào ${saved.output}`);
      });
    },
  };
}

export type Paint = ReturnType<typeof usePaint>;
