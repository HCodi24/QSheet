import { useCallback } from "react";
import { exportDoorsExcel, measureWalls, pickSaveExcel } from "../../api";
import type { Spot } from "../../types";
import type { TabStoreContext } from "./types";

export function useWallTabActions({
  activeTabIdRef,
  getTab,
  updateTab,
}: TabStoreContext) {
  const runWallMeasure = useCallback(
    async (polygon?: Spot[]) => {
      const current = getTab(activeTabIdRef.current);
      if (!current || current.doc.kind !== "pdf") return;
      const tabId = current.id;
      const path = current.doc.info.path;
      const pageIndex = current.pageIndex;

      updateTab(tabId, (t) => ({
        ...t,
        wall: { ...t.wall, measuringWalls: true, error: null },
      }));

      try {
        const res = await measureWalls(path, pageIndex + 1, polygon);
        updateTab(tabId, (t) => ({
          ...t,
          wall: { ...t.wall, measuringWalls: false, wallResult: res },
        }));
      } catch (e) {
        updateTab(tabId, (t) => ({
          ...t,
          wall: { ...t.wall, measuringWalls: false, error: String(e) },
        }));
      }
    },
    [activeTabIdRef, getTab, updateTab]
  );

  const setWallDoorRange = useCallback(
    (range: [number, number]) => {
      const tabId = activeTabIdRef.current;
      if (!tabId) return;
      updateTab(tabId, (t) => ({
        ...t,
        wall: { ...t.wall, doorRange: range },
      }));
    },
    [activeTabIdRef, updateTab]
  );

  const exportDoors = useCallback(async () => {
    const current = getTab(activeTabIdRef.current);
    if (!current || current.doc.kind !== "pdf") return;
    const output = await pickSaveExcel("DATA_CUA.xlsx");
    if (!output) return;

    const tabId = current.id;
    const path = current.doc.info.path;
    const [fromPage, toPage] = current.wall.doorRange;

    updateTab(tabId, (t) => ({
      ...t,
      wall: { ...t.wall, exportingDoors: true, error: null, doorResult: null },
    }));

    try {
      const res = await exportDoorsExcel(path, fromPage, toPage, output);
      updateTab(tabId, (t) => ({
        ...t,
        wall: { ...t.wall, exportingDoors: false, doorResult: res },
      }));
    } catch (e) {
      updateTab(tabId, (t) => ({
        ...t,
        wall: { ...t.wall, exportingDoors: false, error: String(e) },
      }));
    }
  }, [activeTabIdRef, getTab, updateTab]);

  return {
    runWallMeasure,
    setWallDoorRange,
    exportDoors,
  };
}
