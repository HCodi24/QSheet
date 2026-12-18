import { useEffect, useRef, useState } from "react";
import { Compass, FileText, Sparkles } from "lucide-react";
import type { ActiveDoc, DwgSegment, PaintedWalls, Spot } from "../types";
import { allDwgLines, dwgFills, regionDwgLines, viewDwg } from "../api";
import { QSheetLoader } from "./QSheetLoader";

const LAYER_COLORS = [
  "#64748b",
  "#2563eb",
  "#10b981",
  "#f97316",
  "#06b6d4",
  "#e11d48",
  "#eab308",
  "#84cc16",
];

/** One colour per layer: the file's own when asked for, else the app's palette. */
function layerPalette(count: number, fromFile: (string | null)[] | undefined, dark: boolean) {
  const colours: string[] = [];
  const of: number[] = [];
  // Colours that were CAD's white or black: right for lines here, wrong for a filled area.
  const washed: boolean[] = [];
  for (let layer = 0; layer < count; layer++) {
    let colour = LAYER_COLORS[layer % LAYER_COLORS.length];
    let swapped = false;
    const own = fromFile?.[layer];
    if (own) {
      // CAD's white or black is drawn on its own background and would vanish on this one.
      const [r, g, b] = [1, 3, 5].map((i) => parseInt(own.slice(i, i + 2), 16));
      const light = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
      swapped = dark ? light < 0.2 : light > 0.85;
      colour = swapped ? (dark ? "#e2e8f0" : "#0f172a") : own;
    }
    let at = colours.indexOf(colour);
    if (at < 0) at = colours.push(colour) - 1;
    washed[at] = (washed[at] ?? false) || swapped;
    of.push(at);
  }
  return { colours, of, washed };
}

interface DrawingCanvasProps {
  activeTabId: string | null;
  doc: ActiveDoc;
  pdfDataUrl: string | null;
  loading: boolean;
  zoom: number;
  pan: { x: number; y: number };
  drawingRegion: boolean;
  rectRegion: boolean;
  /** Waiting for a click on a wall that serves as a symbol. */
  picking: boolean;
  onPickPoint: (point: Spot) => void;
  painted: PaintedWalls | null;
  paintVisible: boolean;
  paintColours: Record<number, string>;
  regionPoints: Spot[];
  regionClosed: boolean;
  highlightSpot: { spot: Spot; label: string } | null;
  hiddenLayers: Set<number>;
  dark: boolean;
  dwgFull: boolean;
  autocadColours: boolean;
  onZoomChange: (zoom: number) => void;
  onPanChange: (
    next:
      | { x: number; y: number }
      | ((prev: { x: number; y: number }) => { x: number; y: number })
  ) => void;
  onAddRegionPoint: (spot: Spot) => void;
  onCloseRegion: () => void;
  onUndoRegionPoint: () => void;
  onCancelRegion: () => void;
  onOpenPdf: () => void;
  onOpenDwg: () => void;
  onLoadDemo: () => void;
}

export function DrawingCanvas({
  activeTabId,
  doc,
  pdfDataUrl,
  loading,
  zoom,
  pan,
  drawingRegion,
  rectRegion,
  picking,
  onPickPoint,
  painted,
  paintVisible,
  paintColours,
  regionPoints,
  regionClosed,
  highlightSpot,
  hiddenLayers,
  dark,
  dwgFull,
  autocadColours,
  onZoomChange,
  onPanChange,
  onAddRegionPoint,
  onCloseRegion,
  onUndoRegionPoint,
  onCancelRegion,
  onOpenPdf,
  onOpenDwg,
  onLoadDemo,
}: DrawingCanvasProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const overlayRef = useRef<HTMLCanvasElement>(null);
  const imageRef = useRef<HTMLImageElement | null>(null);
  const [imageReady, setImageReady] = useState(0);
  const [dragging, setDragging] = useState(false);
  const dragStartRef = useRef<{ x: number; y: number; panX: number; panY: number } | null>(null);
  const [cursorFrac, setCursorFrac] = useState<Spot | null>(null);
  const [hoverSnap, setHoverSnap] = useState(false);
  const prevTabIdRef = useRef<string | null>(activeTabId);

  // Lines fetched for the part of the drawing on screen, short ones included.
  const [detail, setDetail] = useState<{
    path: string;
    window: [number, number, number, number];
    segments: DwgSegment[];
  } | null>(null);

  // Every line of the drawing, kept only while the "full" setting is on.
  const [full, setFull] = useState<{ path: string; lines: Float32Array } | null>(null);
  const [fullLoading, setFullLoading] = useState(false);
  const dwgPath = doc.kind === "dwg" ? doc.data.path : null;
  const dwgData = doc.kind === "dwg" ? doc.data : null;

  // The solid fills (columns, shaded areas), fetched once per drawing.
  const [fills, setFills] = useState<Float32Array | null>(null);
  useEffect(() => {
    setFills(null);
    if (!dwgPath) return;
    let stale = false;
    dwgFills(dwgPath)
      .then((data) => {
        if (!stale) setFills(data);
      })
      .catch((error) => console.error(error));
    return () => {
      stale = true;
    };
  }, [dwgPath, dwgData]);

  useEffect(() => {
    setFull(null);
    if (!dwgFull || !dwgPath) return;
    let stale = false;
    setFullLoading(true);
    allDwgLines(dwgPath)
      .then((lines) => {
        if (!stale && lines) setFull({ path: dwgPath, lines });
      })
      .catch((error) => console.error(error))
      .finally(() => {
        if (!stale) setFullLoading(false);
      });
    return () => {
      stale = true;
      setFullLoading(false);
    };
  }, [dwgFull, dwgPath]);

  // Every line of a finished region, whatever the zoom: what a scan of the region works on.
  const [scanned, setScanned] = useState<{ region: Spot[]; lines: Float32Array } | null>(null);
  const [scanning, setScanning] = useState(false);
  const scannedLines = regionClosed && scanned?.region === regionPoints ? scanned.lines : null;

  useEffect(() => {
    setScanned(null);
    if (doc.kind !== "dwg" || !regionClosed || regionPoints.length < 3) return;
    const [minX, minY, maxX, maxY] = doc.data.bounds;
    const polygon = regionPoints.map(([fx, fy]): Spot => [
      minX + fx * Math.max(1e-3, maxX - minX),
      maxY - fy * Math.max(1e-3, maxY - minY),
    ]);
    let stale = false;
    setScanning(true);
    regionDwgLines(doc.data.path, polygon)
      .then((lines) => {
        if (!stale && lines) setScanned({ region: regionPoints, lines });
      })
      .catch((error) => console.error(error))
      .finally(() => {
        if (!stale) setScanning(false);
      });
    return () => {
      stale = true;
      setScanning(false);
    };
  }, [dwgPath, regionClosed, regionPoints]);

  // Where drawing coordinates land on a canvas of this size.
  function dwgTransform(bounds: [number, number, number, number], cw: number, ch: number) {
    const [minX, minY, maxX, maxY] = bounds;
    const dw = Math.max(1e-3, maxX - minX);
    const dh = Math.max(1e-3, maxY - minY);
    const pad = 36;
    const scale = Math.min((cw - pad * 2) / dw, (ch - pad * 2) / dh) * zoom;
    const ox = cw / 2 - ((minX + maxX) / 2) * scale + pan.x;
    const oy = ch / 2 + ((minY + maxY) / 2) * scale + pan.y;
    return { scale, ox, oy };
  }

  // The visible part, in drawing coordinates, widened by `margin` of its size on every side.
  function dwgWindow(
    bounds: [number, number, number, number],
    margin: number
  ): { window: [number, number, number, number]; pixel: number } | null {
    const rect = containerRef.current?.getBoundingClientRect();
    if (!rect) return null;
    const { scale, ox, oy } = dwgTransform(bounds, rect.width, rect.height);
    if (!(scale > 0)) return null;
    const mx = rect.width * margin;
    const my = rect.height * margin;
    return {
      window: [
        (-mx - ox) / scale,
        (oy - rect.height - my) / scale,
        (rect.width + mx - ox) / scale,
        (oy + my) / scale,
      ],
      pixel: 1 / scale,
    };
  }

  useEffect(() => {
    if (doc.kind !== "dwg" || dwgFull) return;
    const { path, bounds } = doc.data;
    let stale = false;
    // Wait for the wheel or the drag to settle before asking.
    const timer = setTimeout(() => {
      const view = dwgWindow(bounds, 0.25);
      if (!view) return;
      viewDwg(path, view.window, view.pixel)
        .then((segments) => {
          if (!stale && segments) setDetail({ path, window: view.window, segments });
        })
        .catch((error) => console.error(error));
    }, 120);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [doc, zoom, pan, dwgFull]);

  // Load PDF bitmap image whenever dataUrl changes
  useEffect(() => {
    if (!pdfDataUrl) {
      imageRef.current = null;
      setImageReady((v) => v + 1);
      return;
    }
    let cancelled = false;
    const img = new Image();
    img.onload = () => {
      if (cancelled) return;
      imageRef.current = img;
      setImageReady((v) => v + 1);
    };
    img.src = pdfDataUrl;
    return () => {
      cancelled = true;
    };
  }, [pdfDataUrl]);

  // Esc key cancels polygon drawing
  useEffect(() => {
    if (!drawingRegion) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onCancelRegion();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [drawingRegion, onCancelRegion]);

  // Compute displayed PDF page rectangle inside canvas coordinates
  function getPdfRect(cw: number, ch: number) {
    const img = imageRef.current;
    if (!img || !img.naturalWidth || !img.naturalHeight) return null;
    const pad = 28;
    const baseScale = Math.min((cw - pad * 2) / img.naturalWidth, (ch - pad * 2) / img.naturalHeight);
    const w = img.naturalWidth * baseScale * zoom;
    const h = img.naturalHeight * baseScale * zoom;
    const x = (cw - w) / 2 + pan.x;
    const y = (ch - h) / 2 + pan.y;
    return { x, y, w, h };
  }

  // What region points are fractions of: the PDF page, or the bounds of the DWG.
  function getRegionRect(cw: number, ch: number) {
    if (doc.kind !== "dwg") return getPdfRect(cw, ch);
    const [minX, minY, maxX, maxY] = doc.data.bounds;
    const { scale, ox, oy } = dwgTransform(doc.data.bounds, cw, ch);
    return {
      x: ox + minX * scale,
      y: oy - maxY * scale,
      w: Math.max(1e-3, maxX - minX) * scale,
      h: Math.max(1e-3, maxY - minY) * scale,
    };
  }

  // Center on highlighted beam spot when user clicks a code (skip when simply switching tabs)
  useEffect(() => {
    if (prevTabIdRef.current !== activeTabId) {
      prevTabIdRef.current = activeTabId;
      return;
    }
    if (!highlightSpot || !containerRef.current || !imageRef.current) return;
    const rect = containerRef.current.getBoundingClientRect();
    const img = imageRef.current;
    const targetZoom = Math.max(zoom, 2.2);
    const pad = 28;
    const baseScale = Math.min(
      (rect.width - pad * 2) / img.naturalWidth,
      (rect.height - pad * 2) / img.naturalHeight
    );
    const w = img.naturalWidth * baseScale * targetZoom;
    const h = img.naturalHeight * baseScale * targetZoom;
    const [fx, fy] = highlightSpot.spot;
    onZoomChange(targetZoom);
    onPanChange({
      x: (0.5 - fx) * w,
      y: (0.5 - fy) * h,
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [highlightSpot, activeTabId]);

  // Main render loop (runs on state/resize changes)
  useEffect(() => {
    const canvas = canvasRef.current;
    const container = containerRef.current;
    if (!canvas || !container) return;

    // Full mode adds the lines a batch per frame, so the window keeps answering.
    let frame = 0;
    let wait: ReturnType<typeof setTimeout> | undefined;
    const stopFull = () => {
      clearTimeout(wait);
      cancelAnimationFrame(frame);
    };

    const render = () => {
      stopFull();
      const rect = container.getBoundingClientRect();
      const dpr = window.devicePixelRatio || 1;
      const cw = Math.max(1, Math.floor(rect.width));
      const ch = Math.max(1, Math.floor(rect.height));
      if (canvas.width !== Math.floor(cw * dpr) || canvas.height !== Math.floor(ch * dpr)) {
        canvas.width = Math.floor(cw * dpr);
        canvas.height = Math.floor(ch * dpr);
      }
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, cw, ch);

      if (doc.kind === "pdf") {
        const pageRect = getPdfRect(cw, ch);
        const img = imageRef.current;
        if (pageRect && img) {
          // Subtle paper elevation shadow
          ctx.save();
          ctx.shadowColor = dark ? "rgba(0,0,0,0.55)" : "rgba(15,23,42,0.14)";
          ctx.shadowBlur = 22;
          ctx.shadowOffsetY = 6;
          ctx.fillStyle = "#ffffff";
          ctx.fillRect(pageRect.x, pageRect.y, pageRect.w, pageRect.h);
          ctx.restore();

          ctx.drawImage(img, pageRect.x, pageRect.y, pageRect.w, pageRect.h);

          // Highlight target pin for selected beam code
          if (highlightSpot) {
            const hx = pageRect.x + highlightSpot.spot[0] * pageRect.w;
            const hy = pageRect.y + highlightSpot.spot[1] * pageRect.h;
            ctx.save();
            ctx.beginPath();
            ctx.arc(hx, hy, 18, 0, Math.PI * 2);
            ctx.fillStyle = "rgba(30, 58, 138, 0.16)";
            ctx.fill();
            ctx.lineWidth = 2.5;
            ctx.strokeStyle = "#1e3a8a";
            ctx.stroke();

            ctx.beginPath();
            ctx.arc(hx, hy, 5, 0, Math.PI * 2);
            ctx.fillStyle = "#10b981";
            ctx.fill();

            // Crisp pill tag
            ctx.font = '700 12px "Cascadia Code", monospace';
            const textW = ctx.measureText(highlightSpot.label).width;
            const bx = hx + 16;
            const by = hy - 26;
            ctx.fillStyle = "#0f172a";
            ctx.beginPath();
            ctx.roundRect(bx, by, textW + 16, 24, 6);
            ctx.fill();
            ctx.fillStyle = "#34d399";
            ctx.fillText(highlightSpot.label, bx + 8, by + 16);
            ctx.restore();
          }
        }
      } else if (doc.kind === "dwg") {
        const { scale: baseScale, ox, oy } = dwgTransform(doc.data.bounds, cw, ch);
        // The fetched lines cover one window; outside it, fall back to the overview.
        const now = dwgWindow(doc.data.bounds, 0);
        const covered =
          detail &&
          now &&
          detail.path === doc.data.path &&
          now.window[0] >= detail.window[0] &&
          now.window[1] >= detail.window[1] &&
          now.window[2] <= detail.window[2] &&
          now.window[3] <= detail.window[3];
        const segments = !dwgFull && covered ? detail.segments : doc.data.segments;

        const styles = layerPalette(
          doc.data.layers.length,
          autocadColours ? doc.data.layerColours : undefined,
          dark
        );

        // Solid areas first, so the lines lie over them.
        if (fills) {
          const paths = styles.colours.map(() => new Path2D());
          for (let at = 0; at + 9 <= fills.length; at += 9) {
            const layer = fills[at + 8];
            if (hiddenLayers.has(layer)) continue;
            const colour = styles.of[layer] ?? 0;
            // Drawn on the file's own black or white, a fill of the other would swamp this canvas.
            if (autocadColours && styles.washed[colour]) continue;
            // No allocation in here: there are over a hundred thousand fills to pass per frame.
            let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
            for (let k = 0; k < 8; k += 2) {
              const x = ox + fills[at + k] * baseScale;
              const y = oy - fills[at + k + 1] * baseScale;
              if (x < minX) minX = x;
              if (x > maxX) maxX = x;
              if (y < minY) minY = y;
              if (y > maxY) maxY = y;
            }
            if (maxX < 0 || minX > cw || maxY < 0 || minY > ch) continue;
            if (maxX - minX < 0.6 && maxY - minY < 0.6) continue;
            const path = paths[colour];
            path.moveTo(ox + fills[at] * baseScale, oy - fills[at + 1] * baseScale);
            for (let k = 2; k < 8; k += 2) path.lineTo(ox + fills[at + k] * baseScale, oy - fills[at + k + 1] * baseScale);
            path.closePath();
          }
          ctx.save();
          ctx.globalAlpha = autocadColours ? 1 : 0.5;
          paths.forEach((path, i) => {
            ctx.fillStyle = styles.colours[i];
            ctx.fill(path);
          });
          ctx.restore();
        }
        // Draw CAD vector segments grouped by layer color
        ctx.save();
        ctx.lineWidth = 1.15;
        for (const seg of segments) {
          if (hiddenLayers.has(seg.layer)) continue;
          const x1 = ox + seg.from[0] * baseScale;
          const y1 = oy - seg.from[1] * baseScale;
          const x2 = ox + seg.to[0] * baseScale;
          const y2 = oy - seg.to[1] * baseScale;
          if (
            (x1 < -50 && x2 < -50) ||
            (x1 > cw + 50 && x2 > cw + 50) ||
            (y1 < -50 && y2 < -50) ||
            (y1 > ch + 50 && y2 > ch + 50)
          ) {
            continue;
          }
          ctx.strokeStyle = styles.colours[styles.of[seg.layer] ?? 0];
          ctx.beginPath();
          ctx.moveTo(x1, y1);
          ctx.lineTo(x2, y2);
          ctx.stroke();
        }

        const drawLabels = () => {
        ctx.fillStyle = dark ? "#e2e8f0" : "#0f172a";
        for (const lbl of doc.data.labels) {
          if (hiddenLayers.has(lbl.layer)) continue;
          // True to scale, as CAD shows it; too small to read is left out rather than enlarged.
          const pxSize = lbl.height * baseScale;
          if (pxSize < 3) continue;
          // Text starts at its point and may run either way once rotated.
          const reach = pxSize * lbl.text.length;
          const x = ox + lbl.at[0] * baseScale;
          const y = oy - lbl.at[1] * baseScale;
          if (x < -reach || x > cw + reach || y < -reach || y > ch + reach) continue;
          ctx.save();
          ctx.translate(x, y);
          if (lbl.rotation) ctx.rotate(-lbl.rotation);
          ctx.font = `600 ${pxSize.toFixed(1)}px "Segoe UI", sans-serif`;
          ctx.fillText(lbl.text, 0, 0);
          ctx.restore();
        }
        };
        drawLabels();
        ctx.restore();

        // Drawn over the overview: everything in full mode, else everything in the region.
        const lines = dwgFull ? (full?.path === doc.data.path ? full.lines : null) : scannedLines;
        if (lines) {
          let next = 0;
          const batch = () => {
            const end = Math.min(lines.length, next + 100_000 * 5);
            ctx.save();
            ctx.lineWidth = 1.15;
            // One path per colour is far quicker than one per line.
            const paths = styles.colours.map(() => new Path2D());
            for (; next < end; next += 5) {
              const layer = lines[next + 4];
              if (hiddenLayers.has(layer)) continue;
              const x1 = ox + lines[next] * baseScale;
              const y1 = oy - lines[next + 1] * baseScale;
              const x2 = ox + lines[next + 2] * baseScale;
              const y2 = oy - lines[next + 3] * baseScale;
              if ((x1 < 0 && x2 < 0) || (x1 > cw && x2 > cw) || (y1 < 0 && y2 < 0) || (y1 > ch && y2 > ch)) {
                continue;
              }
              const path = paths[styles.of[layer] ?? 0];
              path.moveTo(x1, y1);
              path.lineTo(x2, y2);
            }
            paths.forEach((path, i) => {
              ctx.strokeStyle = styles.colours[i];
              ctx.stroke(path);
            });
            if (next < lines.length) frame = requestAnimationFrame(batch);
            else drawLabels();
            ctx.restore();
          };
          // Start once the wheel or the drag has settled.
          wait = setTimeout(batch, 200);
        }
      }
    };

    render();
    const ro = new ResizeObserver(render);
    ro.observe(container);
    return () => {
      stopFull();
      ro.disconnect();
    };
  }, [
    doc,
    detail,
    full,
    dwgFull,
    scannedLines,
    imageReady,
    zoom,
    pan,
    highlightSpot,
    hiddenLayers,
    dark,
    autocadColours,
    fills,
  ]);

  // The region polygon, on a canvas of its own above the drawing.
  useEffect(() => {
    const canvas = overlayRef.current;
    const container = containerRef.current;
    if (!canvas || !container) return;

    const render = () => {
      const rect = container.getBoundingClientRect();
      const dpr = window.devicePixelRatio || 1;
      const cw = Math.max(1, Math.floor(rect.width));
      const ch = Math.max(1, Math.floor(rect.height));
      canvas.width = Math.floor(cw * dpr);
      canvas.height = Math.floor(ch * dpr);
      const ctx = canvas.getContext("2d");
      const pageRect = getRegionRect(cw, ch);
      if (!ctx || !pageRect) return;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

      if (doc.kind === "dwg" && !painted && doc.data.painted?.length) {
        const { scale, ox, oy } = dwgTransform(doc.data.bounds, cw, ch);
        ctx.save();
        ctx.globalAlpha = 0.6;
        for (const saved of doc.data.painted) {
          if (hiddenLayers.has(saved.layer)) continue;
          ctx.fillStyle = saved.colour;
          ctx.beginPath();
          for (const quad of saved.quads) {
            quad.forEach(([x, y], i) => ctx[i ? "lineTo" : "moveTo"](ox + x * scale, oy - y * scale));
            ctx.closePath();
          }
          ctx.fill();
        }
        ctx.restore();
      }

      if (painted && paintVisible && doc.kind === "dwg") {
        const { scale, ox, oy } = dwgTransform(doc.data.bounds, cw, ch);
        ctx.save();
        ctx.globalAlpha = 0.6;
        for (const wall of painted.walls) {
          ctx.fillStyle = paintColours[wall.width];
          ctx.beginPath();
          for (const quad of wall.quads) {
            quad.forEach(([x, y], i) => ctx[i ? "lineTo" : "moveTo"](ox + x * scale, oy - y * scale));
            ctx.closePath();
          }
          ctx.fill();
        }
        ctx.restore();
      }

      // Draw polygon region overlay
      if (regionPoints.length > 0) {
        const pts = regionPoints.map(([fx, fy]) => ({
          x: pageRect.x + fx * pageRect.w,
          y: pageRect.y + fy * pageRect.h,
        }));
        ctx.save();
        ctx.beginPath();
        ctx.moveTo(pts[0].x, pts[0].y);
        for (let i = 1; i < pts.length; i++) ctx.lineTo(pts[i].x, pts[i].y);
        if (regionClosed) ctx.closePath();
        // A rectangle shows whole while its second corner follows the cursor.
        const rectPreview = rectRegion && drawingRegion && pts.length === 1 && cursorFrac;
        if (rectPreview) {
          const cx = pageRect.x + cursorFrac[0] * pageRect.w;
          const cy = pageRect.y + cursorFrac[1] * pageRect.h;
          ctx.rect(pts[0].x, pts[0].y, cx - pts[0].x, cy - pts[0].y);
          ctx.fillStyle = "rgba(16, 185, 129, 0.14)";
          ctx.fill();
        }

        if (regionClosed || pts.length >= 3) {
          ctx.fillStyle = "rgba(16, 185, 129, 0.14)";
          ctx.fill();
        }
        ctx.strokeStyle = "#10b981";
        ctx.lineWidth = 2.25;
        ctx.setLineDash(regionClosed ? [] : [6, 4]);
        ctx.stroke();
        ctx.setLineDash([]);

        // Preview rubber-band edge while drawing
        if (drawingRegion && cursorFrac && !rectRegion) {
          const cx = pageRect.x + cursorFrac[0] * pageRect.w;
          const cy = pageRect.y + cursorFrac[1] * pageRect.h;
          ctx.beginPath();
          ctx.moveTo(pts[pts.length - 1].x, pts[pts.length - 1].y);
          ctx.lineTo(cx, cy);
          ctx.strokeStyle = "rgba(16, 185, 129, 0.7)";
          ctx.lineWidth = 1.5;
          ctx.setLineDash([4, 4]);
          ctx.stroke();
          ctx.setLineDash([]);
        }

        // Vertex dots
        pts.forEach((p, idx) => {
          const isSnapFirst = idx === 0 && drawingRegion && pts.length >= 3 && hoverSnap;
          ctx.beginPath();
          ctx.arc(p.x, p.y, isSnapFirst ? 8 : 4.5, 0, Math.PI * 2);
          ctx.fillStyle = isSnapFirst ? "#10b981" : "#ffffff";
          ctx.fill();
          ctx.strokeStyle = "#059669";
          ctx.lineWidth = 2;
          ctx.stroke();
        });
        ctx.restore();
      }
    };

    render();
    const ro = new ResizeObserver(render);
    ro.observe(container);
    return () => ro.disconnect();
  }, [doc, imageReady, zoom, pan, drawingRegion, rectRegion, regionPoints, regionClosed, cursorFrac, hoverSnap, painted, paintVisible, paintColours, hiddenLayers]);

  function toPageFraction(clientX: number, clientY: number): { frac: Spot; px: { x: number; y: number }; pageRect: { x: number; y: number; w: number; h: number } } | null {
    const container = containerRef.current;
    if (!container || doc.kind === "none") return null;
    const rect = container.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    const pageRect = getRegionRect(rect.width, rect.height);
    if (!pageRect) return null;
    const fx = (x - pageRect.x) / pageRect.w;
    const fy = (y - pageRect.y) / pageRect.h;
    return { frac: [fx, fy], px: { x, y }, pageRect };
  }

  function handleWheel(e: React.WheelEvent) {
    if (doc.kind === "none") return;
    e.preventDefault();
    const factor = e.deltaY < 0 ? 1.14 : 1 / 1.14;
    const nextZoom = Math.max(1e-4, zoom * factor);
    const ratio = nextZoom / zoom;
    const rect = containerRef.current?.getBoundingClientRect();
    if (rect) {
      const mx = e.clientX - rect.left - rect.width / 2;
      const my = e.clientY - rect.top - rect.height / 2;
      onPanChange((p) => ({
        x: mx - (mx - p.x) * ratio,
        y: my - (my - p.y) * ratio,
      }));
    }
    onZoomChange(nextZoom);
  }

  function handlePointerDown(e: React.PointerEvent) {
    if (doc.kind === "none") return;
    if (picking && e.button === 0 && doc.kind === "dwg") {
      const rect = e.currentTarget.getBoundingClientRect();
      const { scale, ox, oy } = dwgTransform(doc.data.bounds, rect.width, rect.height);
      onPickPoint([(e.clientX - rect.left - ox) / scale, (oy - (e.clientY - rect.top)) / scale]);
      return;
    }
    if (drawingRegion && e.button === 0) {
      const hit = toPageFraction(e.clientX, e.clientY);
      if (!hit) return;
      const [fx, fy] = hit.frac;
      if (rectRegion && regionPoints.length === 1) {
        const [x0, y0] = regionPoints[0];
        if (fx === x0 || fy === y0) return;
        onAddRegionPoint([fx, y0]);
        onAddRegionPoint([fx, fy]);
        onAddRegionPoint([x0, fy]);
        onCloseRegion();
        return;
      }
      if (regionPoints.length >= 3) {
        const firstX = hit.pageRect.x + regionPoints[0][0] * hit.pageRect.w;
        const firstY = hit.pageRect.y + regionPoints[0][1] * hit.pageRect.h;
        if (Math.hypot(hit.px.x - firstX, hit.px.y - firstY) <= 14) {
          onCloseRegion();
          return;
        }
      }
      // A region may reach past a DWG's lines; on a PDF it stays on the page.
      if (doc.kind === "dwg" || (fx >= 0 && fx <= 1 && fy >= 0 && fy <= 1)) {
        onAddRegionPoint([fx, fy]);
      }
      return;
    }

    if (e.button === 0 || e.button === 1) {
      setDragging(true);
      dragStartRef.current = { x: e.clientX, y: e.clientY, panX: pan.x, panY: pan.y };
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    }
  }

  function handlePointerMove(e: React.PointerEvent) {
    if (dragging && dragStartRef.current) {
      onPanChange({
        x: dragStartRef.current.panX + (e.clientX - dragStartRef.current.x),
        y: dragStartRef.current.panY + (e.clientY - dragStartRef.current.y),
      });
      return;
    }
    if (doc.kind === "pdf" || drawingRegion) {
      const hit = toPageFraction(e.clientX, e.clientY);
      const [hx, hy] = hit?.frac ?? [-1, -1];
      if (hit && (doc.kind === "dwg" || (hx >= 0 && hx <= 1 && hy >= 0 && hy <= 1))) {
        setCursorFrac(hit.frac);
        if (drawingRegion && regionPoints.length >= 3) {
          const firstX = hit.pageRect.x + regionPoints[0][0] * hit.pageRect.w;
          const firstY = hit.pageRect.y + regionPoints[0][1] * hit.pageRect.h;
          setHoverSnap(Math.hypot(hit.px.x - firstX, hit.px.y - firstY) <= 14);
        } else {
          setHoverSnap(false);
        }
      } else {
        setCursorFrac(null);
        setHoverSnap(false);
      }
    }
  }

  function handlePointerUp() {
    setDragging(false);
    dragStartRef.current = null;
  }

  function handleContextMenu(e: React.MouseEvent) {
    if (drawingRegion) {
      e.preventDefault();
      onUndoRegionPoint();
    }
  }

  if (doc.kind === "none") {
    return (
      <div className="relative flex-1 flex items-center justify-center bg-slate-100 dark:bg-slate-950 blueprint-dots p-8 overflow-hidden">
        <div className="w-full max-w-md rounded-2xl bg-white/95 dark:bg-slate-900/95 border border-slate-200 dark:border-slate-800 shadow-sm p-7 text-center">
          <img
            src="/qsheet-icon.svg"
            alt="QSheet"
            className="w-16 h-16 mx-auto mb-4 drop-shadow-sm"
          />
          <h1 className="text-xl font-bold tracking-tight text-slate-900 dark:text-slate-50">
            Mở bản vẽ để bắt đầu bóc tách
          </h1>
          <p className="mt-2 text-sm text-slate-500 dark:text-slate-400 leading-relaxed">
            Hỗ trợ quét mã dầm, kiểm tra bảng thống kê cốt thép, bóc tách data cửa, đo tường gạch và xem trực tiếp file AutoCAD DWG.
          </p>

          <div className="mt-6 grid grid-cols-2 gap-2.5">
            <button
              type="button"
              onClick={onOpenPdf}
              className="inline-flex items-center justify-center gap-2 h-10 px-4 rounded-xl text-sm font-semibold bg-[#1E3A8A] hover:bg-[#172e6e] text-white transition cursor-pointer shadow-xs"
            >
              <FileText className="w-4 h-4" />
              Chọn file PDF
            </button>
            <button
              type="button"
              onClick={onOpenDwg}
              className="inline-flex items-center justify-center gap-2 h-10 px-4 rounded-xl text-sm font-semibold bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 text-slate-800 dark:text-slate-100 transition cursor-pointer"
            >
              <Compass className="w-4 h-4" />
              Mở file DWG
            </button>
          </div>

          <button
            type="button"
            onClick={onLoadDemo}
            className="mt-3 w-full inline-flex items-center justify-center gap-1.5 h-9 px-3 rounded-xl text-xs font-semibold text-emerald-700 dark:text-emerald-400 bg-emerald-50 hover:bg-emerald-100 dark:bg-emerald-950/50 dark:hover:bg-emerald-900/50 border border-emerald-200/80 dark:border-emerald-800/70 transition cursor-pointer"
          >
            <Sparkles className="w-3.5 h-3.5" />
            Mở bản vẽ mẫu để trải nghiệm giao diện ngay
          </button>
        </div>

        {loading && (
          <div className="absolute inset-0 z-20 flex items-center justify-center bg-slate-100/75 dark:bg-slate-950/75 backdrop-blur-[2px]">
            <div className="px-6 py-5 rounded-xl bg-white dark:bg-slate-900 border border-slate-900/[0.08] dark:border-white/[0.08] shadow-[0_12px_32px_rgba(0,0,0,0.08)] dark:shadow-none">
              <QSheetLoader size={56} label="Đang tải bản vẽ…" />
            </div>
          </div>
        )}
      </div>
    );
  }

  return (
    <div
      ref={containerRef}
      onWheel={handleWheel}
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={handlePointerUp}
      onContextMenu={handleContextMenu}
      className={`relative flex-1 bg-slate-100 dark:bg-slate-950 blueprint-dots overflow-hidden select-none ${
        drawingRegion || picking
          ? "cursor-crosshair"
          : dragging
          ? "cursor-grabbing"
          : "cursor-grab"
      }`}
    >
      <canvas ref={canvasRef} className="w-full h-full block" />
      <canvas ref={overlayRef} className="absolute inset-0 w-full h-full pointer-events-none" />

      {/* Top instruction toast while drawing polygon region */}
      {drawingRegion && (
        <div className="absolute top-3 left-1/2 -translate-x-1/2 flex items-center gap-3 px-3.5 py-2 rounded-xl bg-slate-900/92 text-slate-50 text-xs shadow-lg border border-slate-700/80 backdrop-blur">
          <span className="w-2 h-2 rounded-full bg-emerald-400 animate-pulse" />
          <span>
            {rectRegion
              ? regionPoints.length === 0
                ? "Bấm góc thứ nhất của hình chữ nhật"
                : "Bấm góc đối diện để hoàn tất"
              : `Bấm lên bản vẽ để chấm điểm (${regionPoints.length} điểm) · Bấm lại điểm đầu để đóng vùng`}{" "}
            ·{" "}
            <kbd className="px-1 py-0.5 rounded bg-slate-800 text-[10px]">Chuột phải</kbd> bỏ điểm ·{" "}
            <kbd className="px-1 py-0.5 rounded bg-slate-800 text-[10px]">Esc</kbd> huỷ
          </span>
        </div>
      )}

      {/* Loading overlay */}
      {loading && (
        <div className="absolute inset-0 z-20 flex items-center justify-center bg-slate-100/60 dark:bg-slate-950/60 backdrop-blur-[1.5px]">
          <div className="px-5 py-4 rounded-xl bg-white dark:bg-slate-900 border border-slate-900/[0.08] dark:border-white/[0.08] shadow-[0_12px_32px_rgba(0,0,0,0.08)] dark:shadow-none">
            <QSheetLoader
              size={52}
              label="Đang dựng bản vẽ…"
              sublabel={doc.kind === "pdf" ? doc.info.name : doc.data.name}
            />
          </div>
        </div>
      )}

      {/* Bottom HUD Status Pill */}
      <div className="absolute bottom-3 left-3 flex items-center gap-3 px-3 py-1.5 rounded-lg bg-white/90 dark:bg-slate-900/90 border border-slate-200/90 dark:border-slate-800 backdrop-blur text-[11px] font-mono tabular-nums text-slate-600 dark:text-slate-300 shadow-xs">
        {doc.kind === "pdf" ? (
          <>
            <span>PDF · Cuộn để zoom · Kéo để di chuyển</span>
            {cursorFrac && (
              <span className="text-slate-400">
                X {(cursorFrac[0] * 100).toFixed(1)}% · Y {(cursorFrac[1] * 100).toFixed(1)}%
              </span>
            )}
          </>
        ) : (
          <>
            <span>
              DWG · {(dwgFull && full ? full.lines.length / 5 : doc.data.segments.length).toLocaleString("vi-VN")} /{" "}
              {doc.data.totalSegments.toLocaleString("vi-VN")} đoạn nét · {doc.data.layers.length} lớp
            </span>
            {scanning && <span className="text-amber-600 dark:text-amber-400">Đang quét vùng…</span>}
            {scannedLines && (
              <span className="text-emerald-600 dark:text-emerald-400">
                Trong vùng: {(scannedLines.length / 5).toLocaleString("vi-VN")} nét
              </span>
            )}
            {fullLoading && <span className="text-amber-600 dark:text-amber-400">Đang tải đầy đủ nét…</span>}
          </>
        )}
      </div>
    </div>
  );
}
