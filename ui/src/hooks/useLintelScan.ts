import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  exportLintelSheet,
  openPdfInfo,
  pickDwgSymbol,
  pickPdfFile,
  pickSaveExcel,
  readFloorHeightsPdf,
  scanDwgLintels,
} from "../api";
import type { ActiveDoc, LintelTableRow, PdfInfo, Spot, WallCodeGroup } from "../types";

export type PageRange = [number, number];

export interface FloorSummaryItem {
  label: string;
  expandedKeys: string[];
}

export interface LintelScan {
  status: "idle" | "scanning" | "done" | "error";
  scannedDwgName: string | null;
  loadedWorkbookName: string | null;
  rows: LintelTableRow[];
  pilasterRows: LintelTableRow[];
  floorGroups: FloorSummaryItem[];
  totalFloorCount: number;
  incomplete: string[];
  warnings: string[];
  error: string | null;
  wallGroups: WallCodeGroup[];
  pickingGroupId: string | null;
  pickMessage: string | null;
  startPicking: (groupId: string) => void;
  cancelPicking: () => void;
  pickAt: (point: Spot) => Promise<void>;
  renameWallGroup: (groupId: string, code: string) => void;
  addWallGroup: () => void;
  removeWallGroup: (groupId: string) => void;
  removeWallSymbol: (groupId: string, index: number) => void;
  updateRow: (index: number, patch: Partial<Pick<LintelTableRow, "floor" | "kh">>) => void;
  updatePilasterRow: (
    index: number,
    patch: Partial<Pick<LintelTableRow, "floor" | "kh" | "floorCount" | "floorHeightM">>
  ) => void;
  removeFloor: (floorLabel: string) => void;
  loadFromWorkbook: (
    workbookName: string,
    lintels: LintelTableRow[],
    pilasters: LintelTableRow[]
  ) => void;
  // Optional floor-height scanning for the Pilaster ("Bổ trụ") sheet.
  floorHeightPdf: PdfInfo | null;
  floorHeightRange: PageRange;
  floorHeightStatus: "idle" | "scanning" | "done" | "error";
  floorHeightError: string | null;
  floorHeightUsedOcr: boolean;
  hasScannedFloorHeights: boolean;
  setFloorHeightRange: (range: PageRange) => void;
  selectFloorHeightPdf: (pdf: PdfInfo) => void;
  pickFloorHeightPdf: () => Promise<void>;
  scanFloorHeightsPdf: () => Promise<void>;
  clearFloorHeights: () => void;
  arm: () => void;
  clear: () => void;
  resetAll: () => void;
  exportStatus: "idle" | "exporting" | "done" | "error";
  exportedPath: string | null;
  exportedSheets: string[];
  exportError: string | null;
  exportSheet: () => Promise<void>;
}

/** Canonicalizes a floor tag (`T2`, `TẦNG 2`, `HẦM`, `H1`, ...) to match PDF elevation keys. */
export function canonicalFloorKey(raw: string): string {
  const folded = raw
    .trim()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/đ/gi, "D")
    .toUpperCase()
    .replace(/\s+/g, " ");
  if (!folded) return "";
  const tang = folded.match(/^(?:TANG|T\.?)\s*(\d{1,2}[A-Z]?)$/);
  if (tang) return `T${tang[1]}`;
  const hamNum = folded.match(/^(?:TANG\s+)?(?:HAM|H|B)\s*(\d{1,2})$/);
  if (hamNum) return `H${hamNum[1]}`;
  if (folded === "HAM" || folded === "TANG HAM") return "H1";
  if (folded === "TRET" || folded === "TANG TRET") return "TRỆT";
  if (folded === "LUNG" || folded === "TANG LUNG") return "LỬNG";
  if (folded === "SAN THUONG" || folded === "TANG SAN THUONG" || folded === "ST") {
    return "SÂN THƯỢNG";
  }
  if (folded === "TUM" || folded === "TANG TUM") return "TUM";
  const maiNum = folded.match(/^(?:TANG\s+)?MAI\s*(\d{1,2})$/);
  if (maiNum) return `MÁI ${maiNum[1]}`;
  if (folded === "MAI" || folded === "TANG MAI") return "MÁI";
  return folded;
}

/** Expands a single or multi-floor tag (`T2`, `T3-4`, `T3,4`, `T5-16`, `H1-2`) into canonical keys. */
export function expandFloorKeys(raw: string): string[] {
  const folded = raw
    .trim()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/đ/gi, "D")
    .toUpperCase()
    .replace(/\s+/g, " ");
  if (!folded) return [];

  // Multi-floor range or comma list, e.g. "T3-4", "T3,4", "TANG 5-16", "H1-2"
  const multi = folded.match(/^(?:(TANG|T\.?|HAM|H|B)\s*)(\d{1,2})([\s,&+\-~÷\d]+)$/);
  if (multi) {
    const rawPrefix = multi[1];
    const prefix = rawPrefix.startsWith("H") || rawPrefix === "B" ? "H" : "T";
    const expr = `${multi[2]}${multi[3]}`;
    const nums: number[] = [];
    for (const part of expr.split(/[,&+]+/)) {
      const range = part.trim().match(/^(\d{1,2})\s*[-–—~÷]\s*(\d{1,2})$/);
      if (range) {
        const a = Number.parseInt(range[1], 10);
        const b = Number.parseInt(range[2], 10);
        if (a > 0 && b >= a && b - a <= 60) {
          for (let n = a; n <= b; n++) nums.push(n);
        }
      } else {
        const single = part.trim().match(/^(\d{1,2})$/);
        if (single) {
          const n = Number.parseInt(single[1], 10);
          if (n > 0) nums.push(n);
        }
      }
    }
    const unique = Array.from(new Set(nums)).sort((a, b) => a - b);
    if (unique.length > 0) return unique.map((n) => `${prefix}${n}`);
  }

  const single = canonicalFloorKey(raw);
  return single ? [single] : [];
}

function lookupFloorHeight(floor: string, map: Record<string, number>): number | undefined {
  const exact = canonicalFloorKey(floor);
  if (exact && map[exact] !== undefined) return map[exact];
  for (const key of expandFloorKeys(floor)) {
    if (map[key] !== undefined) return map[key];
  }
  return undefined;
}

function applyFloorHeightMap(
  rows: LintelTableRow[],
  map: Record<string, number>
): LintelTableRow[] {
  if (Object.keys(map).length === 0) return rows;
  return rows.map((row) => {
    const matched = lookupFloorHeight(row.floor, map);
    return matched !== undefined ? { ...row, floorHeightM: matched } : row;
  });
}

function floorSortTuple(floor: string): [number, number, string] {
  const trimmed = floor.trim();
  if (!trimmed) return [6, 0, ""];
  const keys = expandFloorKeys(trimmed);
  const first = keys[0] ?? canonicalFloorKey(trimmed);
  const ham = first.match(/^H(\d+)$/);
  if (ham) return [0, Number.parseInt(ham[1], 10), trimmed];
  if (first === "TRỆT") return [1, 0, trimmed];
  if (first === "LỬNG") return [2, 0, trimmed];
  const tang = first.match(/^T(\d+)/);
  if (tang) return [3, Number.parseInt(tang[1], 10), trimmed];
  if (first === "SÂN THƯỢNG" || first === "TUM" || first.startsWith("MÁI")) {
    return [4, 0, trimmed];
  }
  return [5, 0, trimmed];
}

function compareFloors(a: string, b: string): number {
  const [ga, na, sa] = floorSortTuple(a);
  const [gb, nb, sb] = floorSortTuple(b);
  if (ga !== gb) return ga - gb;
  if (na !== nb) return na - nb;
  return sa.localeCompare(sb, undefined, { numeric: true });
}

function sortLintelRows(rows: LintelTableRow[]): LintelTableRow[] {
  return [...rows].sort((a, b) => {
    const fc = compareFloors(a.floor, b.floor);
    if (fc !== 0) return fc;
    const aEmptyKh = a.kh.trim() ? 0 : 1;
    const bEmptyKh = b.kh.trim() ? 0 : 1;
    if (aEmptyKh !== bEmptyKh) return aEmptyKh - bEmptyKh;
    const kc = a.kh.localeCompare(b.kh, undefined, { numeric: true });
    if (kc !== 0) return kc;
    return a.kt.localeCompare(b.kt, undefined, { numeric: true });
  });
}

function mergeRowsByFloor(
  base: LintelTableRow[],
  incoming: LintelTableRow[]
): LintelTableRow[] {
  if (incoming.length === 0) return base;
  if (base.length === 0) return sortLintelRows(incoming);

  const incomingExpanded = new Set<string>();
  const incomingExact = new Set<string>();
  let incomingHasEmptyFloor = false;

  for (const row of incoming) {
    const trimmed = row.floor.trim();
    if (!trimmed) {
      incomingHasEmptyFloor = true;
      continue;
    }
    const exact = canonicalFloorKey(trimmed);
    if (exact) incomingExact.add(exact);
    for (const k of expandFloorKeys(trimmed)) {
      incomingExpanded.add(k);
    }
  }

  // Preserve manual Excel fields (GIAO DẦM/SÀN, CAO TẦNG) when re-scanning an existing floor.
  const prevByFullKey = new Map<string, LintelTableRow>();
  const prevByFloorKt = new Map<string, LintelTableRow>();
  for (const row of base) {
    const f = canonicalFloorKey(row.floor);
    prevByFullKey.set(`${f}|${row.kh}|${row.kt}`, row);
    if (!prevByFloorKt.has(`${f}|${row.kt}`)) {
      prevByFloorKt.set(`${f}|${row.kt}`, row);
    }
  }

  const enrichedIncoming = incoming.map((row) => {
    const f = canonicalFloorKey(row.floor);
    const prev =
      prevByFullKey.get(`${f}|${row.kh}|${row.kt}`) ?? prevByFloorKt.get(`${f}|${row.kt}`);
    if (!prev) return row;
    return {
      ...row,
      floorHeightM:
        row.floorHeightM !== undefined && row.floorHeightM !== null
          ? row.floorHeightM
          : (prev.floorHeightM ?? null),
      beamSlabM:
        row.beamSlabM !== undefined && row.beamSlabM !== null
          ? row.beamSlabM
          : (prev.beamSlabM ?? null),
    };
  });

  const keptBase = base.filter((row) => {
    const trimmed = row.floor.trim();
    if (!trimmed) return !incomingHasEmptyFloor;
    const exact = canonicalFloorKey(trimmed);
    if (exact && incomingExact.has(exact)) return false;
    const keys = expandFloorKeys(trimmed);
    if (keys.some((k) => incomingExpanded.has(k))) return false;
    return true;
  });

  return sortLintelRows([...keptBase, ...enrichedIncoming]);
}

function extractFloorHeightsFromRows(rows: LintelTableRow[]): Record<string, number> {
  const map: Record<string, number> = {};
  for (const row of rows) {
    if (
      row.floorHeightM === null ||
      row.floorHeightM === undefined ||
      !Number.isFinite(row.floorHeightM) ||
      row.floorHeightM <= 0
    ) {
      continue;
    }
    const rounded = Math.round(row.floorHeightM * 100) / 100;
    const exact = canonicalFloorKey(row.floor);
    if (exact) map[exact] = rounded;
    for (const key of expandFloorKeys(row.floor)) {
      map[key] = rounded;
    }
  }
  return map;
}

function summarizeFloors(
  rows: LintelTableRow[],
  pilasterRows: LintelTableRow[]
): { floorGroups: FloorSummaryItem[]; totalFloorCount: number } {
  const seen = new Map<string, string>();
  for (const r of [...rows, ...pilasterRows]) {
    const trimmed = r.floor.trim();
    if (!trimmed) continue;
    const key = canonicalFloorKey(trimmed) || trimmed.toUpperCase();
    if (!seen.has(key)) seen.set(key, trimmed);
  }
  const labels = Array.from(seen.values()).sort(compareFloors);
  const allExpanded = new Set<string>();
  const floorGroups = labels.map((label) => {
    const expandedKeys = expandFloorKeys(label);
    const effective = expandedKeys.length > 0 ? expandedKeys : [label];
    for (const k of effective) allExpanded.add(k);
    return { label, expandedKeys: effective };
  });
  return { floorGroups, totalFloorCount: allExpanded.size };
}

function clampRange([rawFirst, rawLast]: PageRange, pageCount: number): PageRange {
  const max = Math.max(1, pageCount);
  const first = Math.min(Math.max(1, rawFirst), max);
  const last = Math.min(Math.max(first, rawLast), max);
  return [first, last];
}

function defaultWallGroups(): WallCodeGroup[] {
  return [
    { id: "tnn", code: "TNN", symbols: [] },
    { id: "tnt", code: "TNT", symbols: [] },
  ];
}

/** Scans lintel tables & floor-plan walls inside a picked region of the open DWG. */
export function useLintelScan(
  doc: ActiveDoc,
  region: Spot[],
  workbookPath: string | null,
  openPdfs: PdfInfo[]
): LintelScan {
  const [status, setStatus] = useState<LintelScan["status"]>("idle");
  const [scannedDwgName, setScannedDwgName] = useState<string | null>(null);
  const [loadedWorkbookName, setLoadedWorkbookName] = useState<string | null>(null);
  const [rows, setRows] = useState<LintelTableRow[]>([]);
  const [pilasterRows, setPilasterRows] = useState<LintelTableRow[]>([]);
  const [incomplete, setIncomplete] = useState<string[]>([]);
  const [warnings, setWarnings] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [armTick, setArmTick] = useState(0);
  const [wallGroups, setWallGroups] = useState<WallCodeGroup[]>(defaultWallGroups);
  const [pickingGroupId, setPickingGroupId] = useState<string | null>(null);
  const [pickMessage, setPickMessage] = useState<string | null>(null);
  const [floorHeightPdf, setFloorHeightPdf] = useState<PdfInfo | null>(null);
  const [floorHeightRange, setFloorHeightRangeState] = useState<PageRange>([1, 1]);
  const [floorHeightMap, setFloorHeightMap] = useState<Record<string, number>>({});
  const [floorHeightStatus, setFloorHeightStatus] =
    useState<LintelScan["floorHeightStatus"]>("idle");
  const [floorHeightError, setFloorHeightError] = useState<string | null>(null);
  const [floorHeightUsedOcr, setFloorHeightUsedOcr] = useState(false);
  const [exportStatus, setExportStatus] = useState<LintelScan["exportStatus"]>("idle");
  const [exportedPath, setExportedPath] = useState<string | null>(null);
  const [exportedSheets, setExportedSheets] = useState<string[]>([]);
  const [exportError, setExportError] = useState<string | null>(null);

  const path = doc.kind === "dwg" ? doc.data.path : null;
  const dwgName = doc.kind === "dwg" ? doc.data.name : null;
  const bounds = doc.kind === "dwg" ? doc.data.bounds : null;
  const pathRef = useRef<string | null>(path);
  pathRef.current = path;
  const dwgNameRef = useRef<string | null>(dwgName);
  dwgNameRef.current = dwgName;
  const scannedPathRef = useRef<string | null>(null);
  const boundsRef = useRef<[number, number, number, number] | null>(bounds);
  boundsRef.current = bounds;
  const regionRef = useRef<Spot[]>(region);
  regionRef.current = region;
  const wallGroupsRef = useRef<WallCodeGroup[]>(wallGroups);
  wallGroupsRef.current = wallGroups;
  const floorHeightMapRef = useRef<Record<string, number>>(floorHeightMap);
  floorHeightMapRef.current = floorHeightMap;
  const floorHeightPdfRef = useRef<PdfInfo | null>(floorHeightPdf);
  floorHeightPdfRef.current = floorHeightPdf;
  const floorHeightRangeRef = useRef<PageRange>(floorHeightRange);
  floorHeightRangeRef.current = floorHeightRange;
  const openPdfsRef = useRef<PdfInfo[]>(openPdfs);
  openPdfsRef.current = openPdfs;
  const floorHeightReqRef = useRef(0);
  const pickingGroupIdRef = useRef<string | null>(pickingGroupId);
  pickingGroupIdRef.current = pickingGroupId;
  const armedRef = useRef<string | null>(null);
  const lastScannedKeyRef = useRef<string | null>(null);
  const requestRef = useRef(0);
  const rowsRef = useRef<LintelTableRow[]>(rows);
  rowsRef.current = rows;
  const pilasterRowsRef = useRef<LintelTableRow[]>(pilasterRows);
  pilasterRowsRef.current = pilasterRows;
  // Snapshot of rows before the currently active DWG region scan so auto-rescanning on wall-symbol
  // changes replaces only the active region while preserving previously loaded/scanned floors.
  const baseRowsRef = useRef<LintelTableRow[]>([]);
  const basePilasterRowsRef = useRef<LintelTableRow[]>([]);
  const nextGroupSeqRef = useRef(3);
  // The workbook this drawing session last exported to, reused when no workbook is open.
  const lastExportRef = useRef<string | null>(null);
  const exportingRef = useRef(false);
  const exportRequestRef = useRef(0);

  // Default the floor-height PDF selector to the first open PDF when none has been picked yet,
  // and keep its metadata (e.g. pageCount) in sync as open PDF tabs finish loading.
  useEffect(() => {
    if (floorHeightPdf === null) {
      if (openPdfs.length === 0) return;
      setFloorHeightPdf(openPdfs[0]);
      setFloorHeightRangeState([1, 1]);
      return;
    }
    const updated = openPdfs.find((p) => p.path === floorHeightPdf.path);
    if (
      updated &&
      (updated.pageCount !== floorHeightPdf.pageCount || updated.name !== floorHeightPdf.name)
    ) {
      setFloorHeightPdf(updated);
      setFloorHeightRangeState((prev) => clampRange(prev, updated.pageCount));
    }
  }, [openPdfs, floorHeightPdf]);

  const resetExport = useCallback(() => {
    exportRequestRef.current += 1;
    exportingRef.current = false;
    setExportStatus("idle");
    setExportedPath(null);
    setExportedSheets([]);
    setExportError(null);
  }, []);

  const runScan = useCallback(
    (
      targetPath: string,
      targetName: string | null,
      polygon: Spot[],
      isFreshRegion: boolean
    ) => {
      const id = ++requestRef.current;
      const payload = wallGroupsRef.current.map(({ code, symbols }) => ({ code, symbols }));
      if (isFreshRegion) {
        baseRowsRef.current = rowsRef.current;
        basePilasterRowsRef.current = pilasterRowsRef.current;
      }
      const baseLintels = baseRowsRef.current;
      const basePilasters = basePilasterRowsRef.current;
      scannedPathRef.current = targetPath;
      setScannedDwgName(targetName ?? (targetPath.split(/[\\/]/).pop() || targetPath));
      lastScannedKeyRef.current = JSON.stringify(payload);
      setStatus("scanning");
      setIncomplete([]);
      setWarnings([]);
      setError(null);
      resetExport();
      scanDwgLintels(targetPath, polygon, payload)
        .then((result) => {
          if (requestRef.current !== id) return;
          const scannedLintels = result.rows ?? [];
          const scannedPilasters = applyFloorHeightMap(
            result.pilasterRows ?? [],
            floorHeightMapRef.current
          );
          const hasBase = baseLintels.length > 0 || basePilasters.length > 0;
          if (scannedLintels.length === 0 && scannedPilasters.length === 0 && hasBase) {
            setRows(baseLintels);
            setPilasterRows(basePilasters);
            setIncomplete(result.incomplete ?? []);
            setWarnings([
              "Vùng vừa quét không tìm thấy bảng lanh tô/bổ trụ mới — vẫn giữ nguyên các tầng đã có.",
              ...(result.warnings ?? []),
            ]);
            setStatus("done");
            return;
          }
          const mergedLintels = mergeRowsByFloor(baseLintels, scannedLintels);
          const mergedPilasters = mergeRowsByFloor(basePilasters, scannedPilasters);
          setRows(mergedLintels);
          setPilasterRows(mergedPilasters);
          setIncomplete(result.incomplete ?? []);
          setWarnings(result.warnings ?? []);
          setStatus("done");
        })
        .catch((e) => {
          if (requestRef.current !== id) return;
          setStatus("error");
          setError(String(e));
        });
    },
    [resetExport]
  );

  const loadFromWorkbook = useCallback(
    (workbookName: string, lintels: LintelTableRow[], pilasters: LintelTableRow[]) => {
      requestRef.current += 1;
      floorHeightReqRef.current += 1;
      armedRef.current = null;
      scannedPathRef.current = null;
      lastScannedKeyRef.current = null;
      lastExportRef.current = null;
      const sortedLintels = sortLintelRows(lintels);
      const sortedPilasters = sortLintelRows(pilasters);
      const hasSaved = sortedLintels.length > 0 || sortedPilasters.length > 0;
      const savedHeights = extractFloorHeightsFromRows(sortedPilasters);
      const hasSavedHeights = Object.keys(savedHeights).length > 0;
      baseRowsRef.current = sortedLintels;
      basePilasterRowsRef.current = sortedPilasters;
      setRows(sortedLintels);
      setPilasterRows(sortedPilasters);
      setScannedDwgName(null);
      setLoadedWorkbookName(hasSaved ? workbookName : null);
      setIncomplete([]);
      setWarnings([]);
      setError(null);
      setStatus(hasSaved ? "done" : "idle");
      setFloorHeightMap(savedHeights);
      setFloorHeightStatus(hasSavedHeights ? "done" : "idle");
      setFloorHeightError(null);
      setFloorHeightUsedOcr(false);
      resetExport();
    },
    [resetExport]
  );

  const removeFloor = useCallback(
    (floorLabel: string) => {
      const targetKey = canonicalFloorKey(floorLabel) || floorLabel.trim().toUpperCase();
      const keep = (r: LintelTableRow) =>
        (canonicalFloorKey(r.floor) || r.floor.trim().toUpperCase()) !== targetKey;
      const nextLintels = rowsRef.current.filter(keep);
      const nextPilasters = pilasterRowsRef.current.filter(keep);
      baseRowsRef.current = baseRowsRef.current.filter(keep);
      basePilasterRowsRef.current = basePilasterRowsRef.current.filter(keep);
      setRows(nextLintels);
      setPilasterRows(nextPilasters);
      if (nextLintels.length === 0 && nextPilasters.length === 0) {
        setStatus("idle");
        setLoadedWorkbookName(null);
      }
      resetExport();
    },
    [resetExport]
  );

  const arm = useCallback(() => {
    setPickingGroupId(null);
    armedRef.current = pathRef.current;
    setArmTick((n) => n + 1);
  }, []);

  const clear = useCallback(() => {
    requestRef.current += 1;
    armedRef.current = null;
    scannedPathRef.current = null;
    lastScannedKeyRef.current = null;
    baseRowsRef.current = [];
    basePilasterRowsRef.current = [];
    setScannedDwgName(null);
    setLoadedWorkbookName(null);
    setStatus("idle");
    setRows([]);
    setPilasterRows([]);
    setIncomplete([]);
    setWarnings([]);
    setError(null);
    resetExport();
  }, [resetExport]);

  const resetAll = useCallback(() => {
    requestRef.current += 1;
    floorHeightReqRef.current += 1;
    armedRef.current = null;
    scannedPathRef.current = null;
    lastScannedKeyRef.current = null;
    lastExportRef.current = null;
    baseRowsRef.current = [];
    basePilasterRowsRef.current = [];
    nextGroupSeqRef.current = 3;
    setScannedDwgName(null);
    setLoadedWorkbookName(null);
    setStatus("idle");
    setRows([]);
    setPilasterRows([]);
    setIncomplete([]);
    setWarnings([]);
    setError(null);
    setWallGroups(defaultWallGroups());
    setPickingGroupId(null);
    setPickMessage(null);
    setFloorHeightMap({});
    setFloorHeightStatus("idle");
    setFloorHeightError(null);
    setFloorHeightUsedOcr(false);
    setFloorHeightPdf(openPdfsRef.current[0] ?? null);
    setFloorHeightRangeState([1, 1]);
    resetExport();
  }, [resetExport]);

  // Auto-hide pick status notices.
  useEffect(() => {
    if (!pickMessage) return;
    const timer = window.setTimeout(() => setPickMessage(null), 6000);
    return () => window.clearTimeout(timer);
  }, [pickMessage]);

  // Esc cancels hatch symbol picking.
  useEffect(() => {
    if (!pickingGroupId) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setPickingGroupId(null);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pickingGroupId]);

  // Switching document tabs (e.g. to a PDF tab to inspect/scan floor heights) only cancels
  // canvas-bound picking/arming on the previous tab — keep scanned results intact.
  useEffect(() => {
    armedRef.current = null;
    setPickingGroupId(null);
    setPickMessage(null);
  }, [path]);

  // Auto-scan immediately when the user closes a freshly drawn lintel region.
  useEffect(() => {
    if (region.length < 3 || path === null || bounds === null) return;
    if (armedRef.current !== path) return;
    armedRef.current = null;
    const [minX, minY, maxX, maxY] = bounds;
    const polygon = region.map(([fx, fy]): Spot => [
      minX + fx * Math.max(1e-3, maxX - minX),
      maxY - fy * Math.max(1e-3, maxY - minY),
    ]);
    runScan(path, dwgNameRef.current, polygon, true);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [region, path, bounds, armTick]);

  // Auto re-scan when wall codes/symbols change while the scanned DWG region is still active.
  useEffect(() => {
    if (region.length < 3 || path === null || bounds === null) return;
    if (lastScannedKeyRef.current === null || scannedPathRef.current !== path) return;
    const nextKey = JSON.stringify(
      wallGroups.map(({ code, symbols }) => ({ code, symbols }))
    );
    if (nextKey === lastScannedKeyRef.current) return;
    const timer = window.setTimeout(() => {
      const activePath = pathRef.current;
      const activeBounds = boundsRef.current;
      const activeRegion = regionRef.current;
      if (
        !activePath ||
        !activeBounds ||
        activeRegion.length < 3 ||
        scannedPathRef.current !== activePath
      ) {
        return;
      }
      const [minX, minY, maxX, maxY] = activeBounds;
      const polygon = activeRegion.map(([fx, fy]): Spot => [
        minX + fx * Math.max(1e-3, maxX - minX),
        maxY - fy * Math.max(1e-3, maxY - minY),
      ]);
      runScan(activePath, dwgNameRef.current, polygon, false);
    }, 350);
    return () => window.clearTimeout(timer);
  }, [wallGroups, region, path, bounds, runScan]);

  const startPicking = useCallback((groupId: string) => {
    setPickMessage(null);
    setPickingGroupId((curr) => (curr === groupId ? null : groupId));
  }, []);

  const cancelPicking = useCallback(() => {
    setPickingGroupId(null);
  }, []);

  const pickAt = useCallback(async (point: Spot) => {
    const activePath = pathRef.current;
    const targetGroupId = pickingGroupIdRef.current;
    if (!activePath || !targetGroupId) return;
    setPickMessage(null);
    try {
      const found = await pickDwgSymbol(activePath, point);
      if (!found) {
        setPickMessage("Chỗ vừa bấm không có mảng gạch. Hãy bấm vào giữa nét gạch của tường.");
        return;
      }
      setWallGroups((all) =>
        all.map((group) => {
          if (group.id !== targetGroupId) return group;
          const exists = group.symbols.some(
            (s) => s.layer === found.layer && s.pattern === found.pattern
          );
          return exists ? group : { ...group, symbols: [...group.symbols, found] };
        })
      );
      setPickingGroupId(null);
    } catch (e) {
      setPickMessage(String(e));
    }
  }, []);

  const renameWallGroup = useCallback((groupId: string, code: string) => {
    setWallGroups((all) => all.map((g) => (g.id === groupId ? { ...g, code } : g)));
  }, []);

  const addWallGroup = useCallback(() => {
    const seq = nextGroupSeqRef.current++;
    const id = `wall-${seq}`;
    setWallGroups((all) => [...all, { id, code: `T${seq}`, symbols: [] }]);
  }, []);

  const removeWallGroup = useCallback((groupId: string) => {
    setPickingGroupId((curr) => (curr === groupId ? null : curr));
    setWallGroups((all) => (all.length <= 1 ? all : all.filter((g) => g.id !== groupId)));
  }, []);

  const removeWallSymbol = useCallback((groupId: string, index: number) => {
    setWallGroups((all) =>
      all.map((g) =>
        g.id === groupId ? { ...g, symbols: g.symbols.filter((_, i) => i !== index) } : g
      )
    );
  }, []);

  const updateRow = useCallback(
    (index: number, patch: Partial<Pick<LintelTableRow, "floor" | "kh">>) => {
      setRows((all) => all.map((r, i) => (i === index ? { ...r, ...patch } : r)));
      resetExport();
    },
    [resetExport]
  );

  const updatePilasterRow = useCallback(
    (
      index: number,
      patch: Partial<Pick<LintelTableRow, "floor" | "kh" | "floorCount" | "floorHeightM">>
    ) => {
      setPilasterRows((all) =>
        all.map((r, i) => {
          if (i !== index) return r;
          const next = { ...r, ...patch };
          // If the user edits the floor tag (e.g. "T3-4"), keep ST and scanned floor height in sync
          // unless they explicitly passed floorCount / floorHeightM in the same patch.
          if (patch.floor !== undefined) {
            const expanded = expandFloorKeys(patch.floor);
            if (patch.floorCount === undefined && expanded.length > 0) {
              next.floorCount = expanded.length;
            }
            if (patch.floorHeightM === undefined) {
              const matched = lookupFloorHeight(patch.floor, floorHeightMapRef.current);
              if (matched !== undefined) {
                next.floorHeightM = matched;
              }
            }
          }
          if (next.floorCount !== undefined) {
            next.floorCount = Math.max(1, Math.round(next.floorCount));
          }
          return next;
        })
      );
      resetExport();
    },
    [resetExport]
  );

  const setFloorHeightRange = useCallback((range: PageRange) => {
    const maxPages = floorHeightPdfRef.current?.pageCount ?? 1;
    setFloorHeightRangeState(clampRange(range, maxPages));
  }, []);

  const selectFloorHeightPdf = useCallback((pdf: PdfInfo) => {
    setFloorHeightPdf(pdf);
    setFloorHeightRangeState((prev) => clampRange(prev, pdf.pageCount));
    setFloorHeightError(null);
  }, []);

  const pickFloorHeightPdf = useCallback(async () => {
    const picked = await pickPdfFile();
    if (!picked) return;
    try {
      const info = await openPdfInfo(picked);
      setFloorHeightPdf(info);
      setFloorHeightRangeState([1, 1]);
      setFloorHeightError(null);
    } catch (e) {
      setFloorHeightError(String(e));
    }
  }, []);

  const scanFloorHeightsPdf = useCallback(async () => {
    const pdf = floorHeightPdfRef.current;
    if (!pdf) return;
    const id = ++floorHeightReqRef.current;
    const [first, last] = clampRange(floorHeightRangeRef.current, pdf.pageCount);
    setFloorHeightStatus("scanning");
    setFloorHeightError(null);
    try {
      const res = await readFloorHeightsPdf(pdf.path, first, last);
      if (floorHeightReqRef.current !== id) return;
      const nextMap: Record<string, number> = {};
      for (const entry of res.floors) {
        const key = canonicalFloorKey(entry.floor);
        if (key && Number.isFinite(entry.heightM) && entry.heightM > 0) {
          nextMap[key] = Math.round(entry.heightM * 100) / 100;
        }
      }
      if (Object.keys(nextMap).length === 0) {
        setFloorHeightStatus("error");
        setFloorHeightError(
          "Không nhận diện được cao độ tầng nào ở trang đã chọn. Hãy chọn đúng trang Mặt cắt / Mặt đứng."
        );
        return;
      }
      const mergedMap = { ...floorHeightMapRef.current, ...nextMap };
      setFloorHeightMap(mergedMap);
      setFloorHeightUsedOcr(res.usedOcr);
      // Apply ONLY to the floors currently present in the Bổ trụ table.
      setPilasterRows((all) => applyFloorHeightMap(all, mergedMap));
      setFloorHeightStatus("done");
      resetExport();
    } catch (e) {
      if (floorHeightReqRef.current !== id) return;
      setFloorHeightStatus("error");
      setFloorHeightError(String(e));
    }
  }, [resetExport]);

  const clearFloorHeights = useCallback(() => {
    floorHeightReqRef.current += 1;
    setFloorHeightMap({});
    setFloorHeightStatus("idle");
    setFloorHeightError(null);
    setFloorHeightUsedOcr(false);
    setPilasterRows((all) => all.map((r) => ({ ...r, floorHeightM: null })));
    resetExport();
  }, [resetExport]);

  const exportSheet = useCallback(async () => {
    const currentLintels = rowsRef.current;
    const currentPilasters = pilasterRowsRef.current;
    if ((currentLintels.length === 0 && currentPilasters.length === 0) || exportingRef.current) {
      return;
    }
    exportingRef.current = true;
    const id = ++exportRequestRef.current;
    setExportStatus("exporting");
    setExportError(null);
    try {
      let target = workbookPath ?? lastExportRef.current;
      if (!target) {
        target = await pickSaveExcel("LANH_TO_BO_TRU.xlsx");
        if (!target) {
          if (exportRequestRef.current === id) {
            exportingRef.current = false;
            setExportStatus("idle");
          }
          return;
        }
      }
      const written = await exportLintelSheet(target, currentLintels, currentPilasters);
      if (exportRequestRef.current !== id) return;
      const sheets: string[] = [];
      if (currentLintels.length > 0) sheets.push("Lanh tô");
      if (currentPilasters.length > 0) sheets.push("Bổ trụ");
      lastExportRef.current = target;
      setExportedPath(written);
      setExportedSheets(sheets);
      setExportStatus("done");
    } catch (e) {
      if (exportRequestRef.current !== id) return;
      setExportStatus("error");
      setExportError(String(e));
    } finally {
      if (exportRequestRef.current === id) exportingRef.current = false;
    }
  }, [workbookPath]);

  const { floorGroups, totalFloorCount } = useMemo(
    () => summarizeFloors(rows, pilasterRows),
    [rows, pilasterRows]
  );

  return {
    status,
    scannedDwgName,
    loadedWorkbookName,
    rows,
    pilasterRows,
    floorGroups,
    totalFloorCount,
    incomplete,
    warnings,
    error,
    wallGroups,
    pickingGroupId,
    pickMessage,
    startPicking,
    cancelPicking,
    pickAt,
    renameWallGroup,
    addWallGroup,
    removeWallGroup,
    removeWallSymbol,
    updateRow,
    updatePilasterRow,
    removeFloor,
    loadFromWorkbook,
    floorHeightPdf,
    floorHeightRange,
    floorHeightStatus,
    floorHeightError,
    floorHeightUsedOcr,
    hasScannedFloorHeights: Object.keys(floorHeightMap).length > 0,
    setFloorHeightRange,
    selectFloorHeightPdf,
    pickFloorHeightPdf,
    scanFloorHeightsPdf,
    clearFloorHeights,
    arm,
    clear,
    resetAll,
    exportStatus,
    exportedPath,
    exportedSheets,
    exportError,
    exportSheet,
  };
}
