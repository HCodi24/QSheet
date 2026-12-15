import { useCallback, useEffect, useRef, useState } from "react";
import {
  exportDoorsExcel,
  openPdfInfo,
  pickExcelFile,
  pickPdfFile,
  pickSaveExcel,
  readDoorsPdf,
  readMasonryProgress,
} from "../api";
import type { LintelTableRow, PdfInfo, ReadDoorsResult } from "../types";

export interface ResumedStep2Data {
  token: number;
  workbookName: string;
  lintels: LintelTableRow[];
  pilasters: LintelTableRow[];
}

export interface WallMasonryExcel {
  doorPdf: PdfInfo | null;
  doorRange: [number, number];
  loadingDoors: boolean;
  exportingDoors: boolean;
  doorData: ReadDoorsResult | null;
  doorExportOutput: string | null;
  doorError: string | null;
  /** The workbook the current data came from or was saved to. */
  workbookPath: string | null;
  workbookName: string | null;
  /** The step to resume at, from the last successful resume. */
  resumeStep: number | null;
  /** Bumped on each successful resume so UI effects can react. */
  resumeToken: number;
  /** Step 2 rows loaded from the last resumed workbook (if any). */
  resumedStep2: ResumedStep2Data | null;
  resuming: boolean;
  resumeError: string | null;
  pickDoorPdf: () => Promise<void>;
  selectOpenPdf: (pdf: PdfInfo) => void;
  setDoorRange: (range: [number, number]) => void;
  loadDoors: () => Promise<void>;
  exportDoors: () => Promise<void>;
  clearDoors: () => void;
  resumeFromExcel: () => Promise<void>;
  clearResume: () => void;
  resetAll: () => void;
}

function defaultRangeFor(pageCount: number): [number, number] {
  return [1, Math.max(1, Math.min(pageCount, 3))];
}

export function useWallMasonryExcel(
  openPdfs: PdfInfo[],
  activePdf: PdfInfo | null
): WallMasonryExcel {
  const [doorPdf, setDoorPdf] = useState<PdfInfo | null>(null);
  const [doorRange, setDoorRange] = useState<[number, number]>([1, 1]);
  const [loadingDoors, setLoadingDoors] = useState(false);
  const [exportingDoors, setExportingDoors] = useState(false);
  const [doorData, setDoorData] = useState<ReadDoorsResult | null>(null);
  const [doorExportOutput, setDoorExportOutput] = useState<string | null>(null);
  const [doorError, setDoorError] = useState<string | null>(null);
  const [workbookPath, setWorkbookPath] = useState<string | null>(null);
  const [workbookName, setWorkbookName] = useState<string | null>(null);
  const [resumeStep, setResumeStep] = useState<number | null>(null);
  const [resumeToken, setResumeToken] = useState(0);
  const [resumedStep2, setResumedStep2] = useState<ResumedStep2Data | null>(null);
  const [resuming, setResuming] = useState(false);
  const [resumeError, setResumeError] = useState<string | null>(null);
  const manualPdfRef = useRef(false);
  const requestRef = useRef(0);
  const resumeSeqRef = useRef(0);

  // Auto-attach the active/first open PDF if the user hasn't picked one yet,
  // and keep pageCount in sync once an open PDF finishes loading its metadata.
  useEffect(() => {
    if (!doorPdf) {
      const candidate = activePdf ?? openPdfs[0] ?? null;
      if (candidate) {
        setDoorPdf(candidate);
        setDoorRange(defaultRangeFor(candidate.pageCount));
      }
      return;
    }

    const updated = openPdfs.find((p) => p.path === doorPdf.path);
    if (
      updated &&
      (updated.pageCount !== doorPdf.pageCount || updated.name !== doorPdf.name)
    ) {
      const wasPlaceholder = doorPdf.pageCount === 1;
      setDoorPdf(updated);
      if (wasPlaceholder) {
        setDoorRange(defaultRangeFor(updated.pageCount));
      } else {
        setDoorRange(([a, b]) => [
          Math.min(a, updated.pageCount),
          Math.min(b, updated.pageCount),
        ]);
      }
      return;
    }

    if (!manualPdfRef.current && !doorData && activePdf && activePdf.path !== doorPdf.path) {
      requestRef.current += 1;
      setDoorPdf(activePdf);
      setDoorRange(defaultRangeFor(activePdf.pageCount));
    }
  }, [activePdf, openPdfs, doorPdf, doorData]);

  const applyPdf = useCallback((info: PdfInfo, manual: boolean) => {
    manualPdfRef.current = manual;
    requestRef.current += 1;
    setDoorPdf(info);
    setDoorRange(defaultRangeFor(info.pageCount));
    setDoorData(null);
    setDoorExportOutput(null);
    setDoorError(null);
  }, []);

  const pickDoorPdf = useCallback(async () => {
    try {
      const path = await pickPdfFile();
      if (!path) return;
      const info = await openPdfInfo(path);
      applyPdf(info, true);
    } catch (e) {
      setDoorError(String(e));
    }
  }, [applyPdf]);

  const selectOpenPdf = useCallback(
    (pdf: PdfInfo) => {
      if (doorPdf?.path === pdf.path) return;
      applyPdf(pdf, true);
    },
    [applyPdf, doorPdf?.path]
  );

  const loadDoors = useCallback(async () => {
    if (!doorPdf || loadingDoors || exportingDoors) return;
    const request = ++requestRef.current;
    setLoadingDoors(true);
    setDoorError(null);
    setDoorExportOutput(null);
    try {
      const res = await readDoorsPdf(doorPdf.path, doorRange[0], doorRange[1]);
      if (requestRef.current !== request) return;
      setDoorData(res);
    } catch (e) {
      if (requestRef.current !== request) return;
      setDoorError(String(e));
    } finally {
      setLoadingDoors(false);
    }
  }, [doorPdf, doorRange, loadingDoors, exportingDoors]);

  const exportDoors = useCallback(async () => {
    if (!doorPdf || loadingDoors || exportingDoors) return;
    let output: string | null;
    try {
      output = await pickSaveExcel("DATA_CUA.xlsx");
    } catch (e) {
      setDoorError(String(e));
      return;
    }
    if (!output) return;
    const request = ++requestRef.current;
    setExportingDoors(true);
    setDoorError(null);
    setDoorExportOutput(null);
    try {
      const res = await exportDoorsExcel(
        doorPdf.path,
        doorRange[0],
        doorRange[1],
        output
      );
      if (requestRef.current !== request) return;
      setDoorData({
        count: res.count,
        doors: res.doors,
        skipped: res.skipped,
      });
      setDoorExportOutput(res.output);
      setWorkbookPath(res.output);
      setWorkbookName(res.output.split(/[\\/]/).pop() || res.output);
    } catch (e) {
      if (requestRef.current !== request) return;
      setDoorError(String(e));
    } finally {
      setExportingDoors(false);
    }
  }, [doorPdf, doorRange, loadingDoors, exportingDoors]);

  const clearDoors = useCallback(() => {
    requestRef.current += 1;
    setDoorData(null);
    setDoorExportOutput(null);
    setDoorError(null);
  }, []);

  const resumeFromExcel = useCallback(async () => {
    if (loadingDoors || exportingDoors || resuming) return;
    let path: string | null = null;
    try {
      path = await pickExcelFile();
    } catch (e) {
      setResumeError(String(e));
      return;
    }
    if (!path) return;
    setResuming(true);
    setResumeError(null);
    const request = ++requestRef.current;
    try {
      const progress = await readMasonryProgress(path);
      if (requestRef.current !== request) return;
      const nextToken = ++resumeSeqRef.current;
      setDoorData(progress.doors);
      setDoorError(null);
      setDoorExportOutput(null);
      setWorkbookPath(progress.path);
      setWorkbookName(progress.name);
      setResumeStep(progress.nextStep);
      setResumedStep2({
        token: nextToken,
        workbookName: progress.name,
        lintels: progress.lintels ?? [],
        pilasters: progress.pilasters ?? [],
      });
      setResumeToken(nextToken);
    } catch (e) {
      if (requestRef.current !== request) return;
      setResumeError(String(e));
    } finally {
      setResuming(false);
    }
  }, [loadingDoors, exportingDoors, resuming]);

  const clearResume = useCallback(() => {
    setResumeError(null);
  }, []);

  const resetAll = useCallback(() => {
    requestRef.current += 1;
    manualPdfRef.current = false;
    setLoadingDoors(false);
    setExportingDoors(false);
    setResuming(false);
    setDoorData(null);
    setDoorExportOutput(null);
    setDoorError(null);
    setWorkbookPath(null);
    setWorkbookName(null);
    setResumeStep(null);
    setResumedStep2(null);
    setResumeError(null);
    const fallbackPdf = activePdf ?? openPdfs[0] ?? null;
    setDoorPdf(fallbackPdf);
    setDoorRange(fallbackPdf ? defaultRangeFor(fallbackPdf.pageCount) : [1, 1]);
  }, [activePdf, openPdfs]);

  return {
    doorPdf,
    doorRange,
    loadingDoors,
    exportingDoors,
    doorData,
    doorExportOutput,
    doorError,
    workbookPath,
    workbookName,
    resumeStep,
    resumeToken,
    resumedStep2,
    resuming,
    resumeError,
    pickDoorPdf,
    selectOpenPdf,
    setDoorRange,
    loadDoors,
    exportDoors,
    clearDoors,
    resumeFromExcel,
    clearResume,
    resetAll,
  };
}
