import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  BeamCode,
  ColumnMeta,
  DwgPayload,
  ExportBeamResult,
  ExportDoorsResult,
  FloorHeightsResult,
  LintelScanResult,
  LintelTableRow,
  MasonryProgress,
  PdfInfo,
  PdfPageData,
  ReadDoorsResult,
  ScheduleCheck,
  Spot,
  WallCodeGroup,
  WallMeasureResult,
  PaintSymbol,
  PaintedWalls,
  PaintLayerExport,
  PaintMode,
} from "./types";

export const DEFAULT_COLUMNS: ColumnMeta[] = [
  "Tên cấu kiện",
  "Số hiệu",
  "Hình dạng & kích thước (mm)",
  "Kích thước dạng chữ (mm)",
  "Ø (mm)",
  "Chiều dài 1 thanh (mm)",
  "Số C.kiện",
  "Số thanh một CK",
  "Số thanh toàn bộ",
  "Tổng chiều dài (m)",
  "Tổng khối lượng (kg)",
  "Trang PDF",
].map((name, index) => ({ index, name, available: true }));

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** Generates a crisp synthetic architectural structural floor-plan SVG data URL for browser preview mode. */
function makeDemoPdfDataUrl(pageIndex: number): string {
  const floorLabel = `MẶT BẰNG KẾT CẤU DẦM SÀN — TẦNG ${pageIndex + 2}`;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="1120" viewBox="0 0 1600 1120">
    <rect width="1600" height="1120" fill="#ffffff"/>
    <rect x="28" y="28" width="1544" height="1064" fill="none" stroke="#1e293b" stroke-width="3"/>
    <rect x="38" y="38" width="1524" height="1044" fill="none" stroke="#64748b" stroke-width="1"/>
    <!-- Structural grid axes -->
    <g stroke="#94a3b8" stroke-width="1.2" stroke-dasharray="14 6 3 6">
      <line x1="180" y1="120" x2="180" y2="920"/>
      <line x1="520" y1="120" x2="520" y2="920"/>
      <line x1="900" y1="120" x2="900" y2="920"/>
      <line x1="1260" y1="120" x2="1260" y2="920"/>
      <line x1="120" y1="220" x2="1340" y2="220"/>
      <line x1="120" y1="520" x2="1340" y2="520"/>
      <line x1="120" y1="820" x2="1340" y2="820"/>
    </g>
    <!-- Axis bubbles -->
    <g font-family="Segoe UI, sans-serif" font-size="18" font-weight="700" text-anchor="middle" fill="#1e3a8a">
      <circle cx="180" cy="95" r="22" fill="#eff6ff" stroke="#1e3a8a" stroke-width="2"/><text x="180" y="102">1</text>
      <circle cx="520" cy="95" r="22" fill="#eff6ff" stroke="#1e3a8a" stroke-width="2"/><text x="520" y="102">2</text>
      <circle cx="900" cy="95" r="22" fill="#eff6ff" stroke="#1e3a8a" stroke-width="2"/><text x="900" y="102">3</text>
      <circle cx="1260" cy="95" r="22" fill="#eff6ff" stroke="#1e3a8a" stroke-width="2"/><text x="1260" y="102">4</text>
      <circle cx="95" cy="220" r="22" fill="#eff6ff" stroke="#1e3a8a" stroke-width="2"/><text x="95" y="227">A</text>
      <circle cx="95" cy="520" r="22" fill="#eff6ff" stroke="#1e3a8a" stroke-width="2"/><text x="95" y="527">B</text>
      <circle cx="95" cy="820" r="22" fill="#eff6ff" stroke="#1e3a8a" stroke-width="2"/><text x="95" y="827">C</text>
    </g>
    <!-- Beams -->
    <g fill="#f8fafc" stroke="#0f172a" stroke-width="2.4">
      <rect x="180" y="206" width="1080" height="28"/>
      <rect x="180" y="506" width="1080" height="28"/>
      <rect x="180" y="806" width="1080" height="28"/>
      <rect x="166" y="220" width="28" height="600"/>
      <rect x="506" y="220" width="28" height="600"/>
      <rect x="886" y="220" width="28" height="600"/>
      <rect x="1246" y="220" width="28" height="600"/>
      <!-- Secondary beams -->
      <rect x="342" y="234" width="20" height="272"/>
      <rect x="702" y="534" width="20" height="272"/>
    </g>
    <!-- Columns -->
    <g fill="#1e293b">
      <rect x="160" y="200" width="40" height="40"/><rect x="500" y="200" width="40" height="40"/>
      <rect x="880" y="200" width="40" height="40"/><rect x="1240" y="200" width="40" height="40"/>
      <rect x="160" y="500" width="40" height="40"/><rect x="500" y="500" width="40" height="40"/>
      <rect x="880" y="500" width="40" height="40"/><rect x="1240" y="500" width="40" height="40"/>
      <rect x="160" y="800" width="40" height="40"/><rect x="500" y="800" width="40" height="40"/>
      <rect x="880" y="800" width="40" height="40"/><rect x="1240" y="800" width="40" height="40"/>
    </g>
    <!-- Beam code labels -->
    <g font-family="Cascadia Code, monospace" font-size="19" font-weight="700" fill="#b91c1c">
      <text x="310" y="194">D3.10-D1</text>
      <text x="670" y="194">D3.12-D1</text>
      <text x="1040" y="194">D3.15-D2</text>
      <text x="310" y="494">D3.20-D1</text>
      <text x="670" y="494">DCT3.4-D</text>
      <text x="1040" y="494">D3.24-D1</text>
      <text x="310" y="794">D3.40-D1</text>
      <text x="670" y="794">DC3.8-D1</text>
      <text x="1040" y="794">D3.42-DKT</text>
    </g>
    <!-- Dimensions -->
    <g font-family="Segoe UI, sans-serif" font-size="14" fill="#475569" text-anchor="middle">
      <text x="350" y="150">6400</text><text x="710" y="150">7200</text><text x="1080" y="150">6800</text>
    </g>
    <!-- Title block -->
    <g transform="translate(1060, 920)">
      <rect width="480" height="142" fill="#f8fafc" stroke="#0f172a" stroke-width="2"/>
      <line x1="0" y1="46" x2="480" y2="46" stroke="#0f172a" stroke-width="1.5"/>
      <line x1="0" y1="94" x2="480" y2="94" stroke="#0f172a" stroke-width="1.5"/>
      <text x="16" y="30" font-family="Segoe UI, sans-serif" font-size="15" font-weight="700" fill="#0f172a">${floorLabel}</text>
      <text x="16" y="76" font-family="Segoe UI, sans-serif" font-size="13" fill="#334155">TỈ LỆ: 1/100 · ĐƠN VỊ: MM · HỒ SƠ KẾT CẤU MẪU</text>
      <text x="16" y="124" font-family="Segoe UI, sans-serif" font-size="13" font-weight="600" fill="#1e3a8a">QSheet Demo Sheet · Trang ${pageIndex + 1} / 12</text>
    </g>
  </svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

const DEMO_BEAM_CODES: BeamCode[] = [
  { name: "D3.10-D1", spots: [[0.225, 0.168]] },
  { name: "D3.12-D1", spots: [[0.45, 0.168]] },
  { name: "D3.15-D2", spots: [[0.68, 0.168]] },
  { name: "D3.20-D1", spots: [[0.225, 0.436]] },
  { name: "DCT3.4-D", spots: [[0.45, 0.436]] },
  { name: "D3.24-D1", spots: [[0.68, 0.436]] },
  { name: "D3.40-D1", spots: [[0.225, 0.704]] },
  { name: "DC3.8-D1", spots: [[0.45, 0.704]] },
  { name: "D3.42-DKT", spots: [[0.68, 0.704]] },
];

function pointInPolygon([x, y]: Spot, poly: Spot[]): boolean {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, yi] = poly[i];
    const [xj, yj] = poly[j];
    const intersect = yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi;
    if (intersect) inside = !inside;
  }
  return inside;
}

const DEMO_PDF_FILES = [
  { path: "DEMO://KET_CAU_TANG_02_12.pdf", name: "KET_CAU_TANG_02_12.pdf (Demo)", pageCount: 12 },
  { path: "DEMO://KET_CAU_TANG_13_20.pdf", name: "KET_CAU_TANG_13_20.pdf (Demo)", pageCount: 8 },
  { path: "DEMO://KIEN_TRUC_MAT_BANG.pdf", name: "KIEN_TRUC_MAT_BANG.pdf (Demo)", pageCount: 6 },
];

const DEMO_DWG_FILES = [
  { path: "DEMO://MAT_BANG_TANG_03.dwg", name: "MAT_BANG_TANG_03.dwg (Demo)" },
  { path: "DEMO://MAT_BANG_TANG_05.dwg", name: "MAT_BANG_TANG_05.dwg (Demo)" },
];

let demoPdfCursor = 0;
let demoDwgCursor = 0;

function normalizePickedPaths(picked: string | string[] | null): string[] {
  if (!picked) return [];
  return Array.isArray(picked) ? picked : [picked];
}

export async function pickPdfFiles(): Promise<string[]> {
  if (!isTauriRuntime()) {
    const file = DEMO_PDF_FILES[demoPdfCursor % DEMO_PDF_FILES.length];
    demoPdfCursor += 1;
    return [file.path];
  }
  const picked = await open({
    multiple: true,
    filters: [{ name: "Bản vẽ PDF", extensions: ["pdf"] }],
  });
  return normalizePickedPaths(picked);
}

export async function pickDwgFiles(): Promise<string[]> {
  if (!isTauriRuntime()) {
    const file = DEMO_DWG_FILES[demoDwgCursor % DEMO_DWG_FILES.length];
    demoDwgCursor += 1;
    return [file.path];
  }
  const picked = await open({
    multiple: true,
    filters: [{ name: "Bản vẽ AutoCAD DWG", extensions: ["dwg"] }],
  });
  return normalizePickedPaths(picked);
}

export async function pickDrawingFiles(): Promise<string[]> {
  if (!isTauriRuntime()) {
    // Rotate across PDF & DWG demos so multi-tab can be tested in Web Preview
    const pickPdf = (demoPdfCursor + demoDwgCursor) % 2 === 0;
    return pickPdf ? pickPdfFiles() : pickDwgFiles();
  }
  const picked = await open({
    multiple: true,
    filters: [
      { name: "Bản vẽ (PDF, DWG)", extensions: ["pdf", "dwg"] },
      { name: "Bản vẽ PDF", extensions: ["pdf"] },
      { name: "Bản vẽ AutoCAD DWG", extensions: ["dwg"] },
    ],
  });
  return normalizePickedPaths(picked);
}

export async function pickPdfFile(): Promise<string | null> {
  const paths = await pickPdfFiles();
  return paths[0] ?? null;
}

export async function pickDwgFile(): Promise<string | null> {
  const paths = await pickDwgFiles();
  return paths[0] ?? null;
}

export async function pickExcelFile(): Promise<string | null> {
  if (!isTauriRuntime()) {
    return "DEMO://DATA_CUA.xlsx";
  }
  const picked = await open({
    multiple: false,
    filters: [{ name: "Excel Workbook", extensions: ["xlsx"] }],
  });
  return normalizePickedPaths(picked)[0] ?? null;
}

export async function pickSaveExcel(defaultName: string): Promise<string | null> {
  if (!isTauriRuntime()) {
    return `C:\\Exports\\${defaultName}`;
  }
  const picked = await save({
    defaultPath: defaultName,
    filters: [{ name: "Excel Workbook", extensions: ["xlsx"] }],
  });
  return picked ?? null;
}

export async function openPdfInfo(path: string): Promise<PdfInfo> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) {
    const matched = DEMO_PDF_FILES.find((f) => f.path === path);
    if (matched) return { ...matched };
    const fallbackName = path.replace(/^DEMO:\/\//, "") || "KET_CAU_TANG_02_12.pdf";
    return { path, name: `${fallbackName} (Demo)`, pageCount: 12 };
  }
  return invoke<PdfInfo>("open_pdf_info", { path });
}

export async function renderPdfPage(
  path: string,
  index: number,
  longSide = 2400
): Promise<PdfPageData> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) {
    const matched = DEMO_PDF_FILES.find((f) => f.path === path);
    return {
      index,
      pageCount: matched?.pageCount ?? 12,
      dataUrl: makeDemoPdfDataUrl(index),
    };
  }
  return invoke<PdfPageData>("render_pdf_page", { path, index, longSide });
}

/** The lines of the open drawing inside a window of it; null in the browser demo. */
export async function viewDwg(
  path: string,
  window_: [number, number, number, number],
  pixel: number
): Promise<DwgPayload["segments"] | null> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) return null;
  return invoke<DwgPayload["segments"]>("dwg_view", { path, window: window_, pixel });
}

/** Every line of a drawing as x1, y1, x2, y2, layer; null in the browser demo. */
export async function allDwgLines(path: string): Promise<Float32Array | null> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) return null;
  return new Float32Array(await invoke<ArrayBuffer>("dwg_all", { path }));
}

/** The solid fills of a drawing: nine numbers each, four corners (x, y) then the layer. */
export async function dwgFills(path: string): Promise<Float32Array | null> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) return null;
  return new Float32Array(await invoke<ArrayBuffer>("dwg_fills", { path }));
}

/** Every line reaching into a region (drawing coordinates), laid out like `allDwgLines`. */
export async function regionDwgLines(path: string, polygon: Spot[]): Promise<Float32Array | null> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) return null;
  return new Float32Array(await invoke<ArrayBuffer>("dwg_region", { path, polygon }));
}

export async function pickDwgSymbol(path: string, point: Spot): Promise<PaintSymbol | null> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) return null;
  return invoke<PaintSymbol | null>("dwg_pick", { path, point });
}

/**
 * Colours the walls of a region. `mode` "width" paints by wall thickness (the default, as before);
 * "height" asks the backend to also read the wall height from the drawing's labels.
 */
export async function paintDwgWalls(
  path: string,
  polygon: Spot[],
  symbols: PaintSymbol[],
  mode: PaintMode = "width"
): Promise<PaintedWalls> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) return { walls: [], other: 0 };
  return invoke<PaintedWalls>("dwg_paint", { path, polygon, symbols, byHeight: mode === "height" });
}

/** Scans lintel & pilaster tables and wall matches inside a region; empty in the browser demo. */
export async function scanDwgLintels(
  path: string,
  polygon: Spot[],
  wallGroups: Array<Pick<WallCodeGroup, "code" | "symbols">> = []
): Promise<LintelScanResult> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) {
    return { rows: [], pilasterRows: [], incomplete: [], warnings: [] };
  }
  return invoke<LintelScanResult>("dwg_scan_lintels", { path, polygon, wallGroups });
}

/** Writes the lintel ("Lanh tô") and/or pilaster ("Bổ trụ") rows into `workbook`; returns the written path. */
export async function exportLintelSheet(
  workbook: string,
  rows: LintelTableRow[],
  pilasterRows: LintelTableRow[] = []
): Promise<string> {
  if (!isTauriRuntime() || workbook.startsWith("DEMO://")) {
    await new Promise((r) => setTimeout(r, 260));
    return workbook;
  }
  return invoke<string>("export_lintel_sheet", { workbook, rows, pilasterRows });
}

/** Asks where to save a copy of a PDF or DWG; null if the user cancels. */
export async function saveFileCopy(path: string): Promise<string | null> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) return null;
  const name = path.split(/[\\/]/).pop() ?? path;
  const dot = name.lastIndexOf(".");
  const extension = dot > 0 ? name.slice(dot + 1) : "";
  const stem = dot > 0 ? name.slice(0, dot) : name;
  const copyName = extension ? `${stem}_ban-sao.${extension}` : `${stem}_ban-sao`;
  const dir = path.slice(0, path.length - name.length);
  const output = await save({
    defaultPath: `${dir}${copyName}`,
    filters: extension
      ? [{ name: extension.toUpperCase(), extensions: [extension] }]
      : undefined,
  });
  if (output) await invoke("copy_drawing", { path, output });
  return output;
}

/** Saves paint in place, or prompts for a copy when using Save As. */
export async function exportPaintedDwg(
  path: string,
  layers: PaintLayerExport[],
  asNew: boolean
): Promise<{ output: string } | null> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) return null;
  let output: string | null = null;
  if (asNew) {
    output = await save({
      defaultPath: /_to-tuong\.dwg$/i.test(path)
        ? path.replace(/\.dwg$/i, "_2.dwg")
        : path.replace(/\.dwg$/i, "_to-tuong.dwg"),
      filters: [{ name: "AutoCAD DWG", extensions: ["dwg"] }],
    });
    if (!output) return null;
  }
  await invoke("dwg_paint_export", { path, output, layers });
  return { output: output ?? path };
}

const XREF_KEY = "qsheet.xrefFolders";

function savedXrefFolders(): string[] {
  try {
    const folders = JSON.parse(localStorage.getItem(XREF_KEY) ?? "[]");
    return Array.isArray(folders) ? folders.filter((f) => typeof f === "string") : [];
  } catch {
    return [];
  }
}

/** Asks for a folder holding referenced drawings (xref), remembers it, and returns whether one was added. */
export async function addXrefFolder(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  const folder = await open({ directory: true, title: "Chọn thư mục chứa các bản vẽ tham chiếu (xref)" });
  if (typeof folder !== "string") return false;
  localStorage.setItem(XREF_KEY, JSON.stringify([...new Set([...savedXrefFolders(), folder])]));
  return true;
}

export async function readDwgFile(path: string): Promise<DwgPayload> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) {
    // Clean sample DWG wireframe for browser preview
    const segments: DwgPayload["segments"] = [];
    const xs = [0, 6400, 13600, 20400];
    const ys = [0, 5600, 11200];
    for (const x of xs) segments.push({ from: [x, -1200], to: [x, 12400], layer: 0, gap: 0 });
    for (const y of ys) segments.push({ from: [-1200, y], to: [21600, y], layer: 0, gap: 0 });
    for (const y of ys) {
      segments.push({ from: [0, y - 150], to: [20400, y - 150], layer: 1, gap: 0 });
      segments.push({ from: [0, y + 150], to: [20400, y + 150], layer: 1, gap: 0 });
    }
    for (const x of xs) {
      segments.push({ from: [x - 150, 0], to: [x - 150, 11200], layer: 1, gap: 0 });
      segments.push({ from: [x + 150, 0], to: [x + 150, 11200], layer: 1, gap: 0 });
    }
    for (const x of xs) {
      for (const y of ys) {
        const s = 300;
        segments.push(
          { from: [x - s, y - s], to: [x + s, y - s], layer: 2, gap: 0 },
          { from: [x + s, y - s], to: [x + s, y + s], layer: 2, gap: 0 },
          { from: [x + s, y + s], to: [x - s, y + s], layer: 2, gap: 0 },
          { from: [x - s, y + s], to: [x - s, y - s], layer: 2, gap: 0 }
        );
      }
    }
    const matchedDwg = DEMO_DWG_FILES.find((f) => f.path === path);
    const dwgName =
      matchedDwg?.name ??
      `${path.replace(/^DEMO:\/\//, "") || "MAT_BANG_TANG_03.dwg"} (Demo)`;
    return {
      path,
      name: dwgName,
      bounds: [-1500, -1500, 21900, 12700],
      layers: ["0_TRUC", "KC_DAM", "KC_COT", "KT_TUONG"],
      totalSegments: segments.length,
      segments,
      labels: [
        { at: [3200, 11600], height: 320, rotation: 0, text: "D3.10-D1 (300x600)", layer: 1 },
        { at: [10000, 11600], height: 320, rotation: 0, text: "D3.12-D1 (300x600)", layer: 1 },
        { at: [17000, 5950], height: 320, rotation: 0, text: "D3.24-D1 (300x650)", layer: 1 },
      ],
      skipped: 0,
      truncated: false,
      missing: [],
    };
  }
  await invoke("set_xref_folders", { folders: savedXrefFolders() });
  return invoke<DwgPayload>("read_dwg_file", { path });
}

export async function scanBeamCodes(
  path: string,
  index: number,
  polygon?: Spot[]
): Promise<BeamCode[]> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) {
    await new Promise((r) => setTimeout(r, 260));
    if (polygon && polygon.length >= 3) {
      return DEMO_BEAM_CODES.filter((c) => c.spots.some((s) => pointInPolygon(s, polygon)));
    }
    return DEMO_BEAM_CODES;
  }
  return invoke<BeamCode[]>("scan_beam_codes", {
    path,
    index,
    polygon: polygon && polygon.length >= 3 ? polygon : null,
  });
}

export async function listBeamColumns(): Promise<ColumnMeta[]> {
  if (!isTauriRuntime()) return DEFAULT_COLUMNS;
  return invoke<ColumnMeta[]>("list_beam_columns");
}

export async function checkScheduleColumns(
  path: string,
  first: number,
  last: number
): Promise<ScheduleCheck> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) {
    await new Promise((r) => setTimeout(r, 320));
    return {
      pages: [8, 9, 10, 11],
      hasBeam: true,
      columns: DEFAULT_COLUMNS.map((c) => ({ ...c, available: c.index !== 3 })),
    };
  }
  return invoke<ScheduleCheck>("check_schedule_columns", { path, first, last });
}

export async function exportBeamExcel(
  path: string,
  pages: number[],
  codes: string[],
  ticked: boolean[],
  output: string
): Promise<ExportBeamResult> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) {
    await new Promise((r) => setTimeout(r, 360));
    return {
      output,
      suggestedName: "BẢNG THỐNG KÊ CỐT THÉP TẦNG 02.xlsx",
      rows: codes.length * 6,
      suspect: 0,
      fromPictures: 0,
      missing: [],
      reprinted: [],
    };
  }
  return invoke<ExportBeamResult>("export_beam_excel", {
    path,
    pages,
    codes,
    ticked,
    output,
  });
}

export async function readFloorHeightsPdf(
  path: string,
  first: number,
  last: number
): Promise<FloorHeightsResult> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) {
    await new Promise((r) => setTimeout(r, 260));
    return {
      usedOcr: false,
      floors: [
        { floor: "H1", elevationM: -3.4, heightM: 4.0 },
        { floor: "T1", elevationM: 0.6, heightM: 4.0 },
        { floor: "T2", elevationM: 4.6, heightM: 4.0 },
        { floor: "T3", elevationM: 8.6, heightM: 3.1 },
        { floor: "T4", elevationM: 11.7, heightM: 3.1 },
        { floor: "T5", elevationM: 14.8, heightM: 3.1 },
        { floor: "T17", elevationM: 52.0, heightM: 3.5 },
      ],
    };
  }
  return invoke<FloorHeightsResult>("read_floor_heights_pdf", { path, first, last });
}

export async function readDoorsPdf(
  path: string,
  first: number,
  last: number
): Promise<ReadDoorsResult> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) {
    await new Promise((r) => setTimeout(r, 260));
    return {
      count: 4,
      doors: [
        { code: "D1", width: 1000, height: 2200, kind: "Door" },
        { code: "D2", width: 900, height: 2200, kind: "Door" },
        { code: "S1", width: 1600, height: 1500, kind: "Window" },
        { code: "VK1", width: 3200, height: 2800, kind: "Glass" },
      ],
      skipped: [],
    };
  }
  return invoke<ReadDoorsResult>("read_doors_pdf", { path, first, last });
}

export async function exportDoorsExcel(
  path: string,
  first: number,
  last: number,
  output: string
): Promise<ExportDoorsResult> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) {
    await new Promise((r) => setTimeout(r, 300));
    return {
      output,
      count: 4,
      doors: [
        { code: "D1", width: 1000, height: 2200, kind: "Door" },
        { code: "D2", width: 900, height: 2200, kind: "Door" },
        { code: "S1", width: 1600, height: 1500, kind: "Window" },
        { code: "VK1", width: 3200, height: 2800, kind: "Glass" },
      ],
      skipped: [],
    };
  }
  return invoke<ExportDoorsResult>("export_doors_excel", {
    path,
    first,
    last,
    output,
  });
}

export async function readMasonryProgress(
  path: string
): Promise<MasonryProgress> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) {
    await new Promise((r) => setTimeout(r, 260));
    return {
      path,
      name: path.split(/[\\/]/).pop() || "DATA_CUA.xlsx",
      doors: {
        count: 4,
        doors: [
          { code: "D1", width: 1000, height: 2200, kind: "Door" },
          { code: "D2", width: 900, height: 2200, kind: "Door" },
          { code: "S1", width: 1600, height: 1500, kind: "Window" },
          { code: "VK1", width: 3200, height: 2800, kind: "Glass" },
        ],
        skipped: [],
      },
      lintels: [
        { floor: "T2", kh: "TNN100", kt: "LT100x200", kl1t: 1.6, count: 0, floorCount: 1 },
        { floor: "T3-4", kh: "TNT100", kt: "LT100x200", kl1t: 59.9, count: 0, floorCount: 2 },
      ],
      pilasters: [
        {
          floor: "T2",
          kh: "TNN200",
          kt: "BT200x200",
          kl1t: 60.0,
          count: 15,
          floorCount: 1,
          floorHeightM: 4.0,
        },
        {
          floor: "T3-4",
          kh: "TNT100",
          kt: "BT100x200",
          kl1t: 96.1,
          count: 31,
          floorCount: 2,
          floorHeightM: 3.1,
        },
      ],
      completedSteps: [1, 2],
      nextStep: 2,
    };
  }
  return invoke<MasonryProgress>("read_masonry_progress", { path });
}

export async function measureWalls(
  path: string,
  page: number,
  polygon?: Spot[]
): Promise<WallMeasureResult> {
  if (!isTauriRuntime() || path.startsWith("DEMO://")) {
    await new Promise((r) => setTimeout(r, 260));
    return {
      page,
      notes: ["TƯỜNG XÂY GẠCH ỐNG", "TƯỜNG XÂY GẠCH BLOCK"],
      brick: [
        { thickness: 100, metres: 42.65 },
        { thickness: 200, metres: 18.4 },
      ],
      block: [{ thickness: 200, metres: 11.25 }],
    };
  }
  return invoke<WallMeasureResult>("measure_walls", {
    path,
    page,
    polygon: polygon && polygon.length >= 3 ? polygon : null,
  });
}
