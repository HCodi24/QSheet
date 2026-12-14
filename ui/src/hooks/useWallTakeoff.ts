import { useCallback, useState } from "react";
import { exportDoorsExcel, measureWalls, pickSaveExcel } from "../api";
import type {
  ActiveDoc,
  ExportDoorsResult,
  Spot,
  WallMeasureResult,
} from "../types";

export function useWallTakeoff(doc: ActiveDoc, pageIndex: number) {
  const [doorRange, setDoorRange] = useState<[number, number]>([1, 1]);
  const [exportingDoors, setExportingDoors] = useState(false);
  const [doorResult, setDoorResult] = useState<ExportDoorsResult | null>(null);
  const [measuringWalls, setMeasuringWalls] = useState(false);
  const [wallResult, setWallResult] = useState<WallMeasureResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  const resetForPdf = useCallback((pageCount: number) => {
    setDoorRange([1, Math.min(pageCount, 3)]);
    setDoorResult(null);
    setWallResult(null);
    setError(null);
  }, []);

  const runMeasure = useCallback(
    async (polygon?: Spot[]) => {
      if (doc.kind !== "pdf") return;
      setMeasuringWalls(true);
      setError(null);
      try {
        const res = await measureWalls(doc.info.path, pageIndex + 1, polygon);
        setWallResult(res);
      } catch (e) {
        setError(String(e));
      } finally {
        setMeasuringWalls(false);
      }
    },
    [doc, pageIndex]
  );

  const exportDoors = useCallback(async () => {
    if (doc.kind !== "pdf") return;
    const output = await pickSaveExcel("DATA_CUA.xlsx");
    if (!output) return;
    setExportingDoors(true);
    setError(null);
    setDoorResult(null);
    try {
      const res = await exportDoorsExcel(
        doc.info.path,
        doorRange[0],
        doorRange[1],
        output
      );
      setDoorResult(res);
    } catch (e) {
      setError(String(e));
    } finally {
      setExportingDoors(false);
    }
  }, [doc, doorRange]);

  return {
    doorRange,
    exportingDoors,
    doorResult,
    measuringWalls,
    wallResult,
    error,
    setDoorRange,
    setError,
    resetForPdf,
    runMeasure,
    exportDoors,
  };
}
