import { useCallback, useEffect, useRef, useState } from "react";
import { exportLintelSheet, pickDwgSymbol, pickSaveExcel, scanDwgLintels } from "../api";
import type { ActiveDoc, LintelTableRow, Spot, WallCodeGroup } from "../types";

export interface LintelScan {
  status: "idle" | "scanning" | "done" | "error";
  rows: LintelTableRow[];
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
  arm: () => void;
  clear: () => void;
  exportStatus: "idle" | "exporting" | "done" | "error";
  exportedPath: string | null;
  exportError: string | null;
  exportSheet: () => Promise<void>;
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
  workbookPath: string | null
): LintelScan {
  const [status, setStatus] = useState<LintelScan["status"]>("idle");
  const [rows, setRows] = useState<LintelTableRow[]>([]);
  const [incomplete, setIncomplete] = useState<string[]>([]);
  const [warnings, setWarnings] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [armTick, setArmTick] = useState(0);
  const [wallGroups, setWallGroups] = useState<WallCodeGroup[]>(defaultWallGroups);
  const [pickingGroupId, setPickingGroupId] = useState<string | null>(null);
  const [pickMessage, setPickMessage] = useState<string | null>(null);
  const [exportStatus, setExportStatus] = useState<LintelScan["exportStatus"]>("idle");
  const [exportedPath, setExportedPath] = useState<string | null>(null);
  const [exportError, setExportError] = useState<string | null>(null);

  const path = doc.kind === "dwg" ? doc.data.path : null;
  const bounds = doc.kind === "dwg" ? doc.data.bounds : null;
  const pathRef = useRef<string | null>(path);
  pathRef.current = path;
  const boundsRef = useRef<[number, number, number, number] | null>(bounds);
  boundsRef.current = bounds;
  const regionRef = useRef<Spot[]>(region);
  regionRef.current = region;
  const wallGroupsRef = useRef<WallCodeGroup[]>(wallGroups);
  wallGroupsRef.current = wallGroups;
  const pickingGroupIdRef = useRef<string | null>(pickingGroupId);
  pickingGroupIdRef.current = pickingGroupId;
  const armedRef = useRef<string | null>(null);
  const lastScannedKeyRef = useRef<string | null>(null);
  const requestRef = useRef(0);
  const rowsRef = useRef<LintelTableRow[]>(rows);
  rowsRef.current = rows;
  const nextGroupSeqRef = useRef(3);
  // The workbook this drawing session last exported to, reused when no workbook is open.
  const lastExportRef = useRef<string | null>(null);
  const exportingRef = useRef(false);
  const exportRequestRef = useRef(0);

  const resetExport = useCallback(() => {
    exportRequestRef.current += 1;
    exportingRef.current = false;
    setExportStatus("idle");
    setExportedPath(null);
    setExportError(null);
  }, []);

  const runScan = useCallback(
    (targetPath: string, polygon: Spot[]) => {
      const id = ++requestRef.current;
      const payload = wallGroupsRef.current.map(({ code, symbols }) => ({ code, symbols }));
      lastScannedKeyRef.current = JSON.stringify(payload);
      setStatus("scanning");
      setRows([]);
      setIncomplete([]);
      setWarnings([]);
      setError(null);
      resetExport();
      scanDwgLintels(targetPath, polygon, payload)
        .then((result) => {
          if (requestRef.current !== id) return;
          setRows(result.rows);
          setIncomplete(result.incomplete);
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

  const arm = useCallback(() => {
    setPickingGroupId(null);
    armedRef.current = pathRef.current;
    setArmTick((n) => n + 1);
  }, []);

  const clear = useCallback(() => {
    requestRef.current += 1;
    armedRef.current = null;
    lastScannedKeyRef.current = null;
    setStatus("idle");
    setRows([]);
    setIncomplete([]);
    setWarnings([]);
    setError(null);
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

  // A different drawing starts over; the remembered export path belongs to one drawing session.
  useEffect(() => {
    requestRef.current += 1;
    armedRef.current = null;
    lastScannedKeyRef.current = null;
    lastExportRef.current = null;
    setPickingGroupId(null);
    setPickMessage(null);
    setStatus("idle");
    setRows([]);
    setIncomplete([]);
    setWarnings([]);
    setError(null);
    resetExport();
  }, [path, resetExport]);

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
    runScan(path, polygon);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [region, path, bounds, armTick]);

  // Auto re-scan when wall codes/symbols change while a scanned region is still active.
  useEffect(() => {
    if (region.length < 3 || path === null || bounds === null) return;
    if (lastScannedKeyRef.current === null) return;
    const nextKey = JSON.stringify(
      wallGroups.map(({ code, symbols }) => ({ code, symbols }))
    );
    if (nextKey === lastScannedKeyRef.current) return;
    const timer = window.setTimeout(() => {
      const activePath = pathRef.current;
      const activeBounds = boundsRef.current;
      const activeRegion = regionRef.current;
      if (!activePath || !activeBounds || activeRegion.length < 3) return;
      const [minX, minY, maxX, maxY] = activeBounds;
      const polygon = activeRegion.map(([fx, fy]): Spot => [
        minX + fx * Math.max(1e-3, maxX - minX),
        maxY - fy * Math.max(1e-3, maxY - minY),
      ]);
      runScan(activePath, polygon);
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

  const exportSheet = useCallback(async () => {
    const current = rowsRef.current;
    if (current.length === 0 || exportingRef.current) return;
    exportingRef.current = true;
    const id = ++exportRequestRef.current;
    setExportStatus("exporting");
    setExportError(null);
    try {
      let target = workbookPath ?? lastExportRef.current;
      if (!target) {
        target = await pickSaveExcel("LANH_TO.xlsx");
        if (!target) {
          if (exportRequestRef.current === id) {
            exportingRef.current = false;
            setExportStatus("idle");
          }
          return;
        }
      }
      const written = await exportLintelSheet(target, current);
      if (exportRequestRef.current !== id) return;
      lastExportRef.current = target;
      setExportedPath(written);
      setExportStatus("done");
    } catch (e) {
      if (exportRequestRef.current !== id) return;
      setExportStatus("error");
      setExportError(String(e));
    } finally {
      if (exportRequestRef.current === id) exportingRef.current = false;
    }
  }, [workbookPath]);

  return {
    status,
    rows,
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
    arm,
    clear,
    exportStatus,
    exportedPath,
    exportError,
    exportSheet,
  };
}
