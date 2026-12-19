import { useCallback } from "react";
import { renderPdfPage } from "../../api";
import type { RegionShape, RegionTarget, Spot } from "../../types";
import type { PanPoint, TabStoreContext } from "./types";

export function useTabViewportActions(
  { activeTabIdRef, getTab, updateTab }: TabStoreContext,
  pdfLongSide: number
) {
  const changePage = useCallback(
    async (nextIndex: number) => {
      const current = getTab(activeTabIdRef.current);
      if (!current || current.doc.kind !== "pdf") return;
      if (nextIndex < 0 || nextIndex >= current.doc.info.pageCount) return;

      const tabId = current.id;
      const path = current.doc.info.path;

      updateTab(tabId, (t) => ({
        ...t,
        pageIndex: nextIndex,
        loading: true,
        regionPoints: [],
        regionClosed: false,
        drawingRegion: false,
        highlightSpot: null,
      }));

      try {
        const page = await renderPdfPage(path, nextIndex, pdfLongSide);
        updateTab(tabId, (t) =>
          t.pageIndex === nextIndex
            ? {
                ...t,
                pdfDataUrl: page.dataUrl,
                pdfLongSideRendered: pdfLongSide,
                loading: false,
              }
            : t
        );
      } catch (e) {
        updateTab(tabId, (t) => ({
          ...t,
          loading: false,
          beam: { ...t.beam, error: String(e) },
        }));
      }
    },
    [activeTabIdRef, getTab, pdfLongSide, updateTab]
  );

  const setZoom = useCallback(
    (next: number | ((z: number) => number)) => {
      const tabId = activeTabIdRef.current;
      if (!tabId) return;
      updateTab(tabId, (t) => ({
        ...t,
        zoom: typeof next === "function" ? next(t.zoom) : next,
      }));
    },
    [activeTabIdRef, updateTab]
  );

  const setPan = useCallback(
    (next: PanPoint | ((p: PanPoint) => PanPoint)) => {
      const tabId = activeTabIdRef.current;
      if (!tabId) return;
      updateTab(tabId, (t) => ({
        ...t,
        pan: typeof next === "function" ? next(t.pan) : next,
      }));
    },
    [activeTabIdRef, updateTab]
  );

  const fitView = useCallback(() => {
    const tabId = activeTabIdRef.current;
    if (!tabId) return;
    updateTab(tabId, (t) => ({ ...t, zoom: 1, pan: { x: 0, y: 0 } }));
  }, [activeTabIdRef, updateTab]);

  const clearRegionForTab = useCallback(
    (tabId: string, expectedPoints?: Spot[]) => {
      updateTab(tabId, (t) => expectedPoints && t.regionPoints !== expectedPoints ? t : ({
        ...t,
        regionPoints: [],
        regionClosed: false,
        drawingRegion: false,
      }));
    },
    [updateTab]
  );

  const clearRegion = useCallback(() => {
    const tabId = activeTabIdRef.current;
    if (!tabId) return;
    clearRegionForTab(tabId);
  }, [activeTabIdRef, clearRegionForTab]);

  const startRegion = useCallback(
    (target: RegionTarget, paintShape?: RegionShape) => {
      const tabId = activeTabIdRef.current;
      if (!tabId) return;
      updateTab(tabId, (t) => ({
        ...t,
        regionTarget: target,
        paintShape: paintShape ?? t.paintShape,
        regionPoints: [],
        regionClosed: false,
        drawingRegion: true,
      }));
    },
    [activeTabIdRef, updateTab]
  );

  const addRegionPoint = useCallback(
    (spot: Spot) => {
      const tabId = activeTabIdRef.current;
      if (!tabId) return;
      updateTab(tabId, (t) => ({
        ...t,
        regionPoints: [...t.regionPoints, spot],
      }));
    },
    [activeTabIdRef, updateTab]
  );

  const undoRegionPoint = useCallback(() => {
    const tabId = activeTabIdRef.current;
    if (!tabId) return;
    updateTab(tabId, (t) => ({
      ...t,
      regionPoints: t.regionPoints.slice(0, -1),
    }));
  }, [activeTabIdRef, updateTab]);

  const cancelRegion = useCallback(() => {
    const tabId = activeTabIdRef.current;
    if (!tabId) return;
    clearRegionForTab(tabId);
  }, [activeTabIdRef, clearRegionForTab]);

  const setHighlightSpot = useCallback(
    (spot: { spot: Spot; label: string } | null) => {
      const tabId = activeTabIdRef.current;
      if (!tabId) return;
      updateTab(tabId, (t) => ({ ...t, highlightSpot: spot }));
    },
    [activeTabIdRef, updateTab]
  );

  const toggleDwgLayer = useCallback(
    (idx: number) => {
      const tabId = activeTabIdRef.current;
      if (!tabId) return;
      updateTab(tabId, (t) => {
        const next = new Set(t.hiddenLayers);
        if (next.has(idx)) next.delete(idx);
        else next.add(idx);
        return { ...t, hiddenLayers: next };
      });
    },
    [activeTabIdRef, updateTab]
  );

  const showAllDwgLayers = useCallback(() => {
    const tabId = activeTabIdRef.current;
    if (!tabId) return;
    updateTab(tabId, (t) => ({ ...t, hiddenLayers: new Set() }));
  }, [activeTabIdRef, updateTab]);

  return {
    changePage,
    setZoom,
    setPan,
    fitView,
    clearRegion,
    clearRegionForTab,
    startRegion,
    addRegionPoint,
    undoRegionPoint,
    cancelRegion,
    setHighlightSpot,
    toggleDwgLayer,
    showAllDwgLayers,
  };
}
