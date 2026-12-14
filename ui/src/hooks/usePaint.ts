import { useEffect, useState } from "react";
import { exportPaintedDwg, paintDwgWalls, pickDwgSymbol } from "../api";
import type { ActiveDoc, PaintedWalls, PaintSymbol, Spot } from "../types";

interface Result extends PaintedWalls {
  /** What was painted, so the saved file matches what is on screen. */
  polygon: Spot[];
  symbols: PaintSymbol[];
}

const rgb = (hex: string): [number, number, number] => [
  parseInt(hex.slice(1, 3), 16),
  parseInt(hex.slice(3, 5), 16),
  parseInt(hex.slice(5, 7), 16),
];

/** Wall colouring: the symbols and colours chosen, and what is painted on each drawing. */
export function usePaint(doc: ActiveDoc, region: Spot[]) {
  const [symbols, setSymbols] = useState<PaintSymbol[]>([]);
  const [colours, setColours] = useState<Record<number, string>>({ 100: "#e11d48", 200: "#7c3aed" });
  const [results, setResults] = useState<Record<string, Result>>({});
  const [picking, setPicking] = useState(false);
  const [visible, setVisible] = useState(true);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const path = doc.kind === "dwg" ? doc.data.path : null;
  const result = path ? results[path] ?? null : null;

  useEffect(() => {
    setPicking(false);
    setMessage(null);
  }, [path]);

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
    togglePicking: () => setPicking((on) => !on),
    setColour: (width: number, colour: string) => setColours((all) => ({ ...all, [width]: colour })),
    removeSymbol: (at: number) => setSymbols((all) => all.filter((_, i) => i !== at)),
    pickAt: (point: Spot) =>
      run(async () => {
        if (!path) return;
        const found = await pickDwgSymbol(path, point);
        if (!found) {
          setMessage("Chỗ vừa bấm không có mảng gạch. Hãy bấm vào giữa nét gạch của tường.");
          return;
        }
        setSymbols((all) =>
          all.some((s) => s.layer === found.layer && s.pattern === found.pattern) ? all : [...all, found]
        );
        setPicking(false);
      }),
    paintRegion: () =>
      run(async () => {
        if (doc.kind !== "dwg" || region.length < 3) return;
        const [minX, minY, maxX, maxY] = doc.data.bounds;
        const polygon = region.map(([fx, fy]): Spot => [
          minX + fx * Math.max(1e-3, maxX - minX),
          maxY - fy * Math.max(1e-3, maxY - minY),
        ]);
        const painted = await paintDwgWalls(doc.data.path, polygon, symbols);
        setResults((all) => ({ ...all, [doc.data.path]: { ...painted, polygon, symbols } }));
        setVisible(true);
      }),
    clear: () => {
      if (path) setResults(({ [path]: _, ...rest }) => rest);
    },
    save: () =>
      run(async () => {
        if (!path || !result) return;
        const saved = await exportPaintedDwg(path, result.polygon, result.symbols, [
          rgb(colours[100]),
          rgb(colours[200]),
        ]);
        if (saved) setMessage(`Đã lưu ${saved.walls} mảng tường vào ${saved.output}`);
      }),
  };
}

export type Paint = ReturnType<typeof usePaint>;
