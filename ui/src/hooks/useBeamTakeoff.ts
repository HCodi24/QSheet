import { useCallback, useEffect, useState } from "react";
import {
  DEFAULT_COLUMNS,
  checkScheduleColumns,
  exportBeamExcel,
  listBeamColumns,
  pickSaveExcel,
  scanBeamCodes,
} from "../api";
import type {
  ActiveDoc,
  BeamCode,
  ColumnMeta,
  ExportBeamResult,
  Spot,
} from "../types";

export function useBeamTakeoff(doc: ActiveDoc, pageIndex: number) {
  const [codes, setCodes] = useState<BeamCode[]>([]);
  const [inRegion, setInRegion] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [scheduleRange, setScheduleRange] = useState<[number, number]>([1, 1]);
  const [columns, setColumns] = useState<ColumnMeta[]>(DEFAULT_COLUMNS);
  const [ticked, setTicked] = useState<boolean[]>(() =>
    DEFAULT_COLUMNS.map(() => true)
  );
  const [schedulePages, setSchedulePages] = useState<number[] | null>(null);
  const [checkingCols, setCheckingCols] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [exportResult, setExportResult] = useState<ExportBeamResult | null>(
    null
  );
  const [error, setError] = useState<string | null>(null);

  // Load real column names from Rust on mount
  useEffect(() => {
    listBeamColumns()
      .then((cols) => {
        setColumns(cols);
        setTicked(cols.map(() => true));
      })
      .catch(() => {});
  }, []);

  const resetForPdf = useCallback((pageCount: number) => {
    setScheduleRange([1, pageCount]);
    setCodes([]);
    setSchedulePages(null);
    setExportResult(null);
    setError(null);
  }, []);

  const runScan = useCallback(
    async (polygon?: Spot[]) => {
      if (doc.kind !== "pdf") return;
      setScanning(true);
      setError(null);
      setExportResult(null);
      try {
        const found = await scanBeamCodes(doc.info.path, pageIndex, polygon);
        setCodes(found);
        setInRegion(Boolean(polygon && polygon.length >= 3));
        if (found.length === 0) {
          setError(
            `Trang ${pageIndex + 1}${polygon ? " (trong vùng)" : ""}: không thấy mã dạng D3.40-D1`
          );
        }
      } catch (e) {
        setError(String(e));
      } finally {
        setScanning(false);
      }
    },
    [doc, pageIndex]
  );

  const checkColumns = useCallback(async () => {
    if (doc.kind !== "pdf") return;
    setCheckingCols(true);
    setError(null);
    try {
      const checked = await checkScheduleColumns(
        doc.info.path,
        scheduleRange[0],
        scheduleRange[1]
      );
      setSchedulePages(checked.pages);
      setColumns(checked.columns);
      setTicked(checked.columns.map((c) => c.available));
      if (checked.pages.length === 0) {
        setError(
          `Không thấy bảng thống kê thép trong khoảng trang ${scheduleRange[0]}–${scheduleRange[1]}`
        );
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setCheckingCols(false);
    }
  }, [doc, scheduleRange]);

  const toggleColumn = useCallback((idx: number) => {
    setTicked((prev) => prev.map((v, i) => (i === idx ? !v : v)));
  }, []);

  const exportExcel = useCallback(async () => {
    if (doc.kind !== "pdf" || codes.length === 0) return;
    const output = await pickSaveExcel("BANG_THONG_KE_COT_THEP.xlsx");
    if (!output) return;
    setExporting(true);
    setError(null);
    setExportResult(null);
    try {
      const pages =
        schedulePages && schedulePages.length > 0
          ? schedulePages
          : Array.from(
              { length: scheduleRange[1] - scheduleRange[0] + 1 },
              (_, i) => scheduleRange[0] + i
            );
      const res = await exportBeamExcel(
        doc.info.path,
        pages,
        codes.map((c) => c.name),
        ticked,
        output
      );
      setExportResult(res);
    } catch (e) {
      setError(String(e));
    } finally {
      setExporting(false);
    }
  }, [doc, codes, schedulePages, scheduleRange, ticked]);

  return {
    codes,
    inRegion,
    scanning,
    scheduleRange,
    columns,
    ticked,
    schedulePages,
    checkingCols,
    exporting,
    exportResult,
    error,
    setScheduleRange,
    setError,
    resetForPdf,
    runScan,
    checkColumns,
    toggleColumn,
    exportExcel,
  };
}
