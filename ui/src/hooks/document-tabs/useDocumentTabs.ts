import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  DEFAULT_COLUMNS,
  listBeamColumns,
  openPdfInfo,
  readDwgFile,
  renderPdfPage,
} from "../../api";
import type { ColumnMeta } from "../../types";
import {
  basename,
  createEmptyBeamState,
  createEmptyWallState,
  nextTabId,
  normalizePath,
  type DocumentTab,
} from "./types";
import { useBeamTabActions } from "./useBeamTabActions";
import { useTabViewportActions } from "./useTabViewportActions";
import { useWallTabActions } from "./useWallTabActions";

export function useDocumentTabs(
  pdfLongSide: number,
  onDocKindOpened?: (kind: "pdf" | "dwg") => void
) {
  const [defaultColumns, setDefaultColumns] =
    useState<ColumnMeta[]>(DEFAULT_COLUMNS);
  const [tabs, setTabs] = useState<DocumentTab[]>([]);
  const [activeTabId, setActiveTabId] = useState<string | null>(null);

  const tabsRef = useRef<DocumentTab[]>(tabs);
  tabsRef.current = tabs;
  const activeTabIdRef = useRef<string | null>(activeTabId);
  activeTabIdRef.current = activeTabId;
  const defaultColumnsRef = useRef<ColumnMeta[]>(defaultColumns);
  defaultColumnsRef.current = defaultColumns;
  const onDocKindOpenedRef = useRef(onDocKindOpened);
  onDocKindOpenedRef.current = onDocKindOpened;

  // Load real beam column names from Rust once
  useEffect(() => {
    listBeamColumns()
      .then((cols) => {
        setDefaultColumns(cols);
        setTabs((prev) =>
          prev.map((t) =>
            t.beam.schedulePages === null
              ? {
                  ...t,
                  beam: {
                    ...t.beam,
                    columns: cols,
                    ticked: cols.map(() => true),
                  },
                }
              : t
          )
        );
      })
      .catch(() => {});
  }, []);

  const updateTab = useCallback(
    (tabId: string, updater: (tab: DocumentTab) => DocumentTab) => {
      setTabs((prev) => prev.map((t) => (t.id === tabId ? updater(t) : t)));
    },
    []
  );

  const getTab = useCallback((tabId: string | null): DocumentTab | null => {
    if (!tabId) return null;
    return tabsRef.current.find((t) => t.id === tabId) ?? null;
  }, []);

  const storeCtx = useMemo(
    () => ({ activeTabIdRef, getTab, updateTab }),
    [getTab, updateTab]
  );

  const viewportActions = useTabViewportActions(storeCtx, pdfLongSide);
  const beamActions = useBeamTabActions(storeCtx);
  const wallActions = useWallTabActions(storeCtx);

  const openPdfPaths = useCallback(
    async (paths: string[]) => {
      if (paths.length === 0) return;

      const toLoad: Array<{ id: string; path: string }> = [];
      let focusId: string | null = null;
      const newTabs: DocumentTab[] = [];

      for (const rawPath of paths) {
        const norm = normalizePath(rawPath);
        const existing =
          tabsRef.current.find((t) => normalizePath(t.path) === norm) ??
          newTabs.find((t) => normalizePath(t.path) === norm);

        if (existing) {
          focusId = existing.id;
          continue;
        }

        const id = nextTabId();
        const name = basename(rawPath);
        const placeholder: DocumentTab = {
          id,
          kind: "pdf",
          path: rawPath,
          name,
          doc: { kind: "pdf", info: { path: rawPath, name, pageCount: 1 } },
          loading: true,
          pageIndex: 0,
          pdfDataUrl: null,
          pdfLongSideRendered: pdfLongSide,
          zoom: 1,
          pan: { x: 0, y: 0 },
          drawingRegion: false,
          regionTarget: "beam",
          regionPoints: [],
          regionClosed: false,
          highlightSpot: null,
          hiddenLayers: new Set(),
          beam: createEmptyBeamState(defaultColumnsRef.current),
          wall: createEmptyWallState(),
        };
        newTabs.push(placeholder);
        toLoad.push({ id, path: rawPath });
        focusId = id;
      }

      if (newTabs.length > 0) {
        setTabs((prev) => [...prev, ...newTabs]);
      }
      if (focusId) {
        setActiveTabId(focusId);
        onDocKindOpenedRef.current?.("pdf");
      }

      await Promise.all(
        toLoad.map(async ({ id, path }) => {
          try {
            const info = await openPdfInfo(path);
            updateTab(id, (t) => ({
              ...t,
              name: info.name,
              doc: { kind: "pdf", info },
              beam: { ...t.beam, scheduleRange: [1, info.pageCount] },
              wall: {
                ...t.wall,
                doorRange: [1, Math.min(info.pageCount, 3)],
              },
            }));

            const page = await renderPdfPage(path, 0, pdfLongSide);
            updateTab(id, (t) => ({
              ...t,
              pdfDataUrl: page.dataUrl,
              pdfLongSideRendered: pdfLongSide,
              loading: false,
            }));
          } catch (e) {
            updateTab(id, (t) => ({
              ...t,
              loading: false,
              beam: { ...t.beam, error: String(e) },
            }));
          }
        })
      );
    },
    [pdfLongSide, updateTab]
  );

  const openDwgPaths = useCallback(
    async (paths: string[]) => {
      if (paths.length === 0) return;

      const toLoad: Array<{ id: string; path: string }> = [];
      let focusId: string | null = null;
      const newTabs: DocumentTab[] = [];

      for (const rawPath of paths) {
        const norm = normalizePath(rawPath);
        const existing =
          tabsRef.current.find((t) => normalizePath(t.path) === norm) ??
          newTabs.find((t) => normalizePath(t.path) === norm);

        if (existing) {
          focusId = existing.id;
          continue;
        }

        const id = nextTabId();
        const name = basename(rawPath);
        const placeholder: DocumentTab = {
          id,
          kind: "dwg",
          path: rawPath,
          name,
          doc: { kind: "none" },
          loading: true,
          pageIndex: 0,
          pdfDataUrl: null,
          pdfLongSideRendered: pdfLongSide,
          zoom: 1,
          pan: { x: 0, y: 0 },
          drawingRegion: false,
          regionTarget: "beam",
          regionPoints: [],
          regionClosed: false,
          highlightSpot: null,
          hiddenLayers: new Set(),
          beam: createEmptyBeamState(defaultColumnsRef.current),
          wall: createEmptyWallState(),
        };
        newTabs.push(placeholder);
        toLoad.push({ id, path: rawPath });
        focusId = id;
      }

      if (newTabs.length > 0) {
        setTabs((prev) => [...prev, ...newTabs]);
      }
      if (focusId) {
        setActiveTabId(focusId);
        onDocKindOpenedRef.current?.("dwg");
      }

      await Promise.all(
        toLoad.map(async ({ id, path }) => {
          try {
            const data = await readDwgFile(path);
            updateTab(id, (t) => ({
              ...t,
              name: data.name,
              doc: { kind: "dwg", data },
              loading: false,
            }));
          } catch (e) {
            updateTab(id, (t) => ({
              ...t,
              loading: false,
              beam: { ...t.beam, error: String(e) },
            }));
          }
        })
      );
    },
    [pdfLongSide, updateTab]
  );

  /** Reads a saved-over drawing again, in any tab showing it, keeping the view. */
  const reloadDwg = useCallback(
    async (path: string) => {
      const target = normalizePath(path);
      const open = tabsRef.current.filter(
        (t) => t.doc.kind === "dwg" && normalizePath(t.doc.data.path) === target
      );
      if (open.length === 0) return;
      const canonical = open[0].doc.kind === "dwg" ? open[0].doc.data.path : path;
      const data = await readDwgFile(canonical);
      for (const { id } of open) updateTab(id, (t) => ({ ...t, doc: { kind: "dwg", data } }));
    },
    [updateTab]
  );

  const openDrawingPaths = useCallback(
    async (paths: string[]) => {
      const pdfs: string[] = [];
      const dwgs: string[] = [];
      for (const p of paths) {
        if (p.toLowerCase().endsWith(".dwg")) dwgs.push(p);
        else pdfs.push(p);
      }
      if (pdfs.length > 0) await openPdfPaths(pdfs);
      if (dwgs.length > 0) await openDwgPaths(dwgs);
    },
    [openPdfPaths, openDwgPaths]
  );

  const selectTab = useCallback((tabId: string) => {
    const target = tabsRef.current.find((t) => t.id === tabId);
    if (!target) return;
    setActiveTabId(tabId);
    onDocKindOpenedRef.current?.(target.kind);
  }, []);

  const closeTab = useCallback((tabId: string) => {
    setTabs((prev) => {
      const idx = prev.findIndex((t) => t.id === tabId);
      if (idx === -1) return prev;
      const next = prev.filter((t) => t.id !== tabId);

      if (activeTabIdRef.current === tabId) {
        const fallback = next[idx] ?? next[idx - 1] ?? null;
        setActiveTabId(fallback ? fallback.id : null);
      }
      return next;
    });
  }, []);

  const activeTab = useMemo(
    () => tabs.find((t) => t.id === activeTabId) ?? null,
    [tabs, activeTabId]
  );

  // Re-render active PDF automatically when PDF resolution changes
  useEffect(() => {
    if (
      !activeTab ||
      activeTab.doc.kind !== "pdf" ||
      activeTab.loading ||
      !activeTab.pdfDataUrl ||
      activeTab.pdfLongSideRendered === pdfLongSide
    ) {
      return;
    }

    const tabId = activeTab.id;
    const path = activeTab.doc.info.path;
    const pageIndex = activeTab.pageIndex;
    let cancelled = false;

    updateTab(tabId, (t) => ({ ...t, loading: true }));
    renderPdfPage(path, pageIndex, pdfLongSide)
      .then((page) => {
        if (cancelled) return;
        updateTab(tabId, (t) =>
          t.pageIndex === pageIndex
            ? {
                ...t,
                pdfDataUrl: page.dataUrl,
                pdfLongSideRendered: pdfLongSide,
                loading: false,
              }
            : { ...t, loading: false }
        );
      })
      .catch((e) => {
        if (cancelled) return;
        updateTab(tabId, (t) => ({
          ...t,
          loading: false,
          beam: { ...t.beam, error: String(e) },
        }));
      });

    return () => {
      cancelled = true;
    };
  }, [activeTab, pdfLongSide, updateTab]);

  const closeRegion = useCallback(() => {
    const current = getTab(activeTabIdRef.current);
    if (!current) return;
    const { id: tabId, regionTarget, regionPoints } = current;
    updateTab(tabId, (t) => ({
      ...t,
      drawingRegion: false,
      regionClosed: true,
    }));
    if (regionTarget === "beam") {
      beamActions.runBeamScan(regionPoints);
    } else if (regionTarget === "wall") {
      wallActions.runWallMeasure(regionPoints);
    }
  }, [getTab, updateTab, beamActions.runBeamScan, wallActions.runWallMeasure]);

  return {
    tabs,
    activeTabId,
    activeTab,
    defaultColumns,
    openPdfPaths,
    openDwgPaths,
    openDrawingPaths,
    reloadDwg,
    selectTab,
    closeTab,
    closeRegion,
    ...viewportActions,
    ...beamActions,
    ...wallActions,
  };
}
