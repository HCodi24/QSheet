import { useCallback } from "react";
import {
  checkScheduleColumns,
  exportBeamExcel,
  pickSaveExcel,
  scanBeamCodes,
} from "../../api";
import type { Spot } from "../../types";
import type { TabStoreContext } from "./types";

export function useBeamTabActions({
  activeTabIdRef,
  getTab,
  updateTab,
}: TabStoreContext) {
  const runBeamScan = useCallback(
    async (polygon?: Spot[]) => {
      const current = getTab(activeTabIdRef.current);
      if (!current || current.doc.kind !== "pdf") return;
      const tabId = current.id;
      const path = current.doc.info.path;
      const pageIndex = current.pageIndex;

      updateTab(tabId, (t) => ({
        ...t,
        beam: { ...t.beam, scanning: true, error: null, exportResult: null },
      }));

      try {
        const found = await scanBeamCodes(path, pageIndex, polygon);
        updateTab(tabId, (t) => ({
          ...t,
          beam: {
            ...t.beam,
            scanning: false,
            codes: found,
            inRegion: Boolean(polygon && polygon.length >= 3),
            error:
              found.length === 0
                ? `Trang ${pageIndex + 1}${polygon ? " (trong vùng)" : ""}: không thấy mã dạng D3.40-D1`
                : null,
          },
        }));
      } catch (e) {
        updateTab(tabId, (t) => ({
          ...t,
          beam: { ...t.beam, scanning: false, error: String(e) },
        }));
      }
    },
    [activeTabIdRef, getTab, updateTab]
  );

  const setBeamScheduleRange = useCallback(
    (range: [number, number]) => {
      const tabId = activeTabIdRef.current;
      if (!tabId) return;
      updateTab(tabId, (t) => ({
        ...t,
        beam: { ...t.beam, scheduleRange: range },
      }));
    },
    [activeTabIdRef, updateTab]
  );

  const checkBeamColumns = useCallback(async () => {
    const current = getTab(activeTabIdRef.current);
    if (!current || current.doc.kind !== "pdf") return;
    const tabId = current.id;
    const path = current.doc.info.path;
    const [fromPage, toPage] = current.beam.scheduleRange;

    updateTab(tabId, (t) => ({
      ...t,
      beam: { ...t.beam, checkingCols: true, error: null },
    }));

    try {
      const checked = await checkScheduleColumns(path, fromPage, toPage);
      updateTab(tabId, (t) => ({
        ...t,
        beam: {
          ...t.beam,
          checkingCols: false,
          schedulePages: checked.pages,
          columns: checked.columns,
          ticked: checked.columns.map((c) => c.available),
          error:
            checked.pages.length === 0
              ? `Không thấy bảng thống kê thép trong khoảng trang ${fromPage}–${toPage}`
              : null,
        },
      }));
    } catch (e) {
      updateTab(tabId, (t) => ({
        ...t,
        beam: { ...t.beam, checkingCols: false, error: String(e) },
      }));
    }
  }, [activeTabIdRef, getTab, updateTab]);

  const toggleBeamColumn = useCallback(
    (idx: number) => {
      const tabId = activeTabIdRef.current;
      if (!tabId) return;
      updateTab(tabId, (t) => ({
        ...t,
        beam: {
          ...t.beam,
          ticked: t.beam.ticked.map((v, i) => (i === idx ? !v : v)),
        },
      }));
    },
    [activeTabIdRef, updateTab]
  );

  const exportBeam = useCallback(async () => {
    const current = getTab(activeTabIdRef.current);
    if (!current || current.doc.kind !== "pdf" || current.beam.codes.length === 0)
      return;
    const output = await pickSaveExcel("BANG_THONG_KE_COT_THEP.xlsx");
    if (!output) return;

    const tabId = current.id;
    const path = current.doc.info.path;
    const { schedulePages, scheduleRange, codes, ticked } = current.beam;

    updateTab(tabId, (t) => ({
      ...t,
      beam: { ...t.beam, exporting: true, error: null, exportResult: null },
    }));

    try {
      const pages =
        schedulePages && schedulePages.length > 0
          ? schedulePages
          : Array.from(
              { length: scheduleRange[1] - scheduleRange[0] + 1 },
              (_, i) => scheduleRange[0] + i
            );
      const res = await exportBeamExcel(
        path,
        pages,
        codes.map((c) => c.name),
        ticked,
        output
      );
      updateTab(tabId, (t) => ({
        ...t,
        beam: { ...t.beam, exporting: false, exportResult: res },
      }));
    } catch (e) {
      updateTab(tabId, (t) => ({
        ...t,
        beam: { ...t.beam, exporting: false, error: String(e) },
      }));
    }
  }, [activeTabIdRef, getTab, updateTab]);

  return {
    runBeamScan,
    setBeamScheduleRange,
    checkBeamColumns,
    toggleBeamColumn,
    exportBeam,
  };
}
