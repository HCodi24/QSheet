import { useCallback, useEffect, useRef, useState } from "react";
import {
  isTauriRuntime,
  openPdfInfo,
  pickDwgFile,
  pickPdfFile,
  readDwgFile,
  renderPdfPage,
} from "./api";
import { BeamPanel } from "./components/BeamPanel";
import { DrawingCanvas } from "./components/DrawingCanvas";
import { DwgLayerPanel } from "./components/DwgLayerPanel";
import { InspectorDock, InspectorDragPill } from "./components/InspectorDock";
import { LeftSidebar, type SidebarTab } from "./components/LeftSidebar";
import { SettingsModal, type SettingsSection } from "./components/settings";
import { TopBar } from "./components/TopBar";
import { WallPanel } from "./components/WallPanel";
import { useAppUpdater } from "./hooks/useAppUpdater";
import { useBeamTakeoff } from "./hooks/useBeamTakeoff";
import { useInspectorLayout } from "./hooks/useInspectorLayout";
import { useWallTakeoff } from "./hooks/useWallTakeoff";
import type { ActiveDoc, RegionTarget, Spot } from "./types";

export default function App() {
  const isNative = isTauriRuntime();
  const [dark, setDark] = useState(false);
  const [tab, setTab] = useState<SidebarTab>("beam");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsSection, setSettingsSection] =
    useState<SettingsSection>("appearance");
  const [pdfLongSide, setPdfLongSide] = useState(2400);

  // Document & Viewport state
  const [doc, setDoc] = useState<ActiveDoc>({ kind: "none" });
  const [pageIndex, setPageIndex] = useState(0);
  const [pdfDataUrl, setPdfDataUrl] = useState<string | null>(null);
  const [loadingDoc, setLoadingDoc] = useState(false);
  const [zoom, setZoom] = useState(1);
  const [fitSignal, setFitSignal] = useState(0);

  // Interactive polygon region state
  const [drawingRegion, setDrawingRegion] = useState(false);
  const [regionTarget, setRegionTarget] = useState<RegionTarget>("beam");
  const [regionPoints, setRegionPoints] = useState<Spot[]>([]);
  const [regionClosed, setRegionClosed] = useState(false);
  const [highlightSpot, setHighlightSpot] = useState<{
    spot: Spot;
    label: string;
  } | null>(null);

  // DWG layer visibility
  const [hiddenLayers, setHiddenLayers] = useState<Set<number>>(new Set());

  // Feature hooks
  const workspaceRef = useRef<HTMLDivElement>(null);
  const updater = useAppUpdater(isNative);
  const inspector = useInspectorLayout(workspaceRef);
  const beam = useBeamTakeoff(doc, pageIndex);
  const wall = useWallTakeoff(doc, pageIndex);

  // Sync dark mode class on root
  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
  }, [dark]);

  const clearRegion = useCallback(() => {
    setRegionPoints([]);
    setRegionClosed(false);
    setDrawingRegion(false);
  }, []);

  const loadPdfAt = useCallback(
    async (path: string) => {
      setLoadingDoc(true);
      beam.setError(null);
      wall.setError(null);
      try {
        const info = await openPdfInfo(path);
        setDoc({ kind: "pdf", info });
        setPageIndex(0);
        beam.resetForPdf(info.pageCount);
        wall.resetForPdf(info.pageCount);
        clearRegion();
        setHighlightSpot(null);
        setZoom(1);
        setFitSignal((v) => v + 1);
        if (tab === "dwg") setTab("beam");

        const page = await renderPdfPage(path, 0, pdfLongSide);
        setPdfDataUrl(page.dataUrl);
      } catch (e) {
        beam.setError(String(e));
      } finally {
        setLoadingDoc(false);
      }
    },
    [tab, pdfLongSide, beam.resetForPdf, beam.setError, wall.resetForPdf, wall.setError, clearRegion]
  );

  const handleOpenPdf = useCallback(async () => {
    const path = await pickPdfFile();
    if (!path) return;
    await loadPdfAt(path);
  }, [loadPdfAt]);

  const handleLoadDemo = useCallback(async () => {
    await loadPdfAt("DEMO://KET_CAU_TANG_02_12.pdf");
  }, [loadPdfAt]);

  const handleOpenDwg = useCallback(async () => {
    const path = await pickDwgFile();
    if (!path) return;
    setLoadingDoc(true);
    beam.setError(null);
    try {
      const data = await readDwgFile(path);
      setDoc({ kind: "dwg", data });
      setPdfDataUrl(null);
      setHiddenLayers(new Set());
      clearRegion();
      setHighlightSpot(null);
      setZoom(1);
      setFitSignal((v) => v + 1);
      setTab("dwg");
    } catch (e) {
      beam.setError(String(e));
    } finally {
      setLoadingDoc(false);
    }
  }, [beam.setError, clearRegion]);

  const handleChangePage = useCallback(
    async (nextIndex: number) => {
      if (doc.kind !== "pdf") return;
      if (nextIndex < 0 || nextIndex >= doc.info.pageCount) return;
      setPageIndex(nextIndex);
      setLoadingDoc(true);
      clearRegion();
      setHighlightSpot(null);
      try {
        const page = await renderPdfPage(doc.info.path, nextIndex, pdfLongSide);
        setPdfDataUrl(page.dataUrl);
      } catch (e) {
        beam.setError(String(e));
      } finally {
        setLoadingDoc(false);
      }
    },
    [doc, pdfLongSide, beam.setError, clearRegion]
  );

  const handleChangePdfLongSide = useCallback(
    async (nextLongSide: number) => {
      setPdfLongSide(nextLongSide);
      if (doc.kind !== "pdf") return;
      setLoadingDoc(true);
      try {
        const page = await renderPdfPage(
          doc.info.path,
          pageIndex,
          nextLongSide
        );
        setPdfDataUrl(page.dataUrl);
      } catch (e) {
        beam.setError(String(e));
      } finally {
        setLoadingDoc(false);
      }
    },
    [doc, pageIndex, beam.setError]
  );

  const startRegionFor = useCallback((target: RegionTarget) => {
    setRegionTarget(target);
    setRegionPoints([]);
    setRegionClosed(false);
    setDrawingRegion(true);
  }, []);

  const handleCloseRegion = useCallback(() => {
    setDrawingRegion(false);
    setRegionClosed(true);
    if (regionTarget === "beam") {
      beam.runScan(regionPoints);
    } else {
      wall.runMeasure(regionPoints);
    }
  }, [regionPoints, regionTarget, beam.runScan, wall.runMeasure]);

  const handleToggleDwgLayer = useCallback((idx: number) => {
    setHiddenLayers((prev) => {
      const next = new Set(prev);
      if (next.has(idx)) next.delete(idx);
      else next.add(idx);
      return next;
    });
  }, []);

  const hasPdf = doc.kind === "pdf";
  const pageCount = hasPdf ? doc.info.pageCount : 0;

  return (
    <div className="h-screen w-screen flex flex-col bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 overflow-hidden">
      <TopBar
        doc={doc}
        pageIndex={pageIndex}
        zoom={zoom}
        drawingRegion={drawingRegion}
        isNative={isNative}
        loading={loadingDoc}
        onOpenPdf={handleOpenPdf}
        onOpenDwg={handleOpenDwg}
        onChangePage={handleChangePage}
        onZoomIn={() => setZoom((z) => z * 1.25)}
        onZoomOut={() => setZoom((z) => Math.max(1e-4, z / 1.25))}
        onFitView={() => {
          setZoom(1);
          setFitSignal((v) => v + 1);
        }}
        onToggleRegion={() => {
          if (drawingRegion) {
            setDrawingRegion(false);
            setRegionPoints([]);
          } else {
            startRegionFor(tab === "wall" ? "wall" : "beam");
          }
        }}
      />

      <main className="flex-1 flex min-h-0 overflow-hidden">
        {/* Left Activity Rail */}
        <LeftSidebar
          activeTab={tab}
          inspectorOpen={!inspector.collapsed}
          hasDwg={doc.kind === "dwg"}
          dwgLayerCount={doc.kind === "dwg" ? doc.data.layers.length : 0}
          settingsOpen={settingsOpen}
          updateAvailableVersion={updater.updateAvailableVersion}
          updateBusy={updater.updateBusy}
          onSelectTab={(nextTab) => {
            if (nextTab === tab && !inspector.collapsed) {
              inspector.setCollapsed(true);
            } else {
              setTab(nextTab);
              inspector.setCollapsed(false);
            }
          }}
          onOpenSettings={() => setSettingsOpen(true)}
          onOpenUpdate={() => {
            setSettingsSection("about");
            setSettingsOpen(true);
          }}
        />

        {/* Workspace Frame with rounded inner top-left corner */}
        <div
          ref={workspaceRef}
          className={`relative flex-1 flex ${
            inspector.side === "left" ? "flex-row-reverse" : "flex-row"
          } min-w-0 min-h-0 overflow-hidden rounded-tl-xl border-t border-l border-slate-900/[0.08] dark:border-white/[0.08] bg-slate-50 dark:bg-slate-950`}
        >
          {/* Interactive Blueprint / CAD Canvas */}
          <DrawingCanvas
            doc={doc}
            pdfDataUrl={pdfDataUrl}
            loading={loadingDoc}
            zoom={zoom}
            fitSignal={fitSignal}
            drawingRegion={drawingRegion}
            regionPoints={regionPoints}
            regionClosed={regionClosed}
            highlightSpot={highlightSpot}
            hiddenLayers={hiddenLayers}
            dark={dark}
            onZoomChange={setZoom}
            onAddRegionPoint={(spot) =>
              setRegionPoints((pts) => [...pts, spot])
            }
            onCloseRegion={handleCloseRegion}
            onUndoRegionPoint={() => setRegionPoints((pts) => pts.slice(0, -1))}
            onCancelRegion={() => {
              setDrawingRegion(false);
              setRegionPoints([]);
            }}
            onOpenPdf={handleOpenPdf}
            onOpenDwg={handleOpenDwg}
            onLoadDemo={handleLoadDemo}
          />

          {/* Dockable, Resizable & Collapsible Inspector Panel */}
          <InspectorDock
            tab={tab}
            side={inspector.side}
            width={inspector.width}
            collapsed={inspector.collapsed}
            resizing={inspector.resizing}
            dockDrag={inspector.dockDrag}
            dwgLayerCount={doc.kind === "dwg" ? doc.data.layers.length : null}
            onCollapse={() => inspector.setCollapsed(true)}
            onExpand={() => inspector.setCollapsed(false)}
            onStartResize={inspector.startResize}
            onResetWidth={inspector.resetWidth}
            onNudgeWidth={inspector.nudgeWidth}
            onStartDockDrag={inspector.startDockDrag}
          >
            {tab === "beam" && (
              <BeamPanel
                hasPdf={hasPdf}
                pageCount={pageCount}
                currentPage={pageIndex}
                codes={beam.codes}
                inRegion={beam.inRegion}
                scanning={beam.scanning}
                regionActive={drawingRegion || regionClosed}
                scheduleRange={beam.scheduleRange}
                columns={beam.columns}
                ticked={beam.ticked}
                schedulePages={beam.schedulePages}
                checkingCols={beam.checkingCols}
                exporting={beam.exporting}
                exportResult={beam.exportResult}
                error={beam.error}
                onScanPage={() => {
                  clearRegion();
                  beam.runScan();
                }}
                onStartRegionScan={() => startRegionFor("beam")}
                onClearRegion={clearRegion}
                onSelectSpot={(spot, label) =>
                  setHighlightSpot({ spot, label })
                }
                onChangeScheduleRange={beam.setScheduleRange}
                onCheckColumns={beam.checkColumns}
                onToggleColumn={beam.toggleColumn}
                onExportExcel={beam.exportExcel}
              />
            )}

            {tab === "wall" && (
              <WallPanel
                hasPdf={hasPdf}
                pageCount={pageCount}
                currentPage={pageIndex}
                doorRange={wall.doorRange}
                exportingDoors={wall.exportingDoors}
                doorResult={wall.doorResult}
                measuringWalls={wall.measuringWalls}
                wallResult={wall.wallResult}
                error={wall.error}
                onChangeDoorRange={wall.setDoorRange}
                onExportDoors={wall.exportDoors}
                onMeasureWholePage={() => {
                  clearRegion();
                  wall.runMeasure();
                }}
                onStartRegionMeasure={() => startRegionFor("wall")}
              />
            )}

            {tab === "dwg" && (
              <DwgLayerPanel
                dwgData={doc.kind === "dwg" ? doc.data : null}
                hiddenLayers={hiddenLayers}
                onToggleLayer={handleToggleDwgLayer}
                onShowAllLayers={() => setHiddenLayers(new Set())}
                onOpenDwg={handleOpenDwg}
              />
            )}
          </InspectorDock>
        </div>
      </main>

      <InspectorDragPill tab={tab} dockDrag={inspector.dockDrag} />

      <SettingsModal
        open={settingsOpen}
        section={settingsSection}
        dark={dark}
        isNative={isNative}
        pdfLongSide={pdfLongSide}
        appVersion={updater.appVersion}
        updateState={updater.updateState}
        onClose={() => setSettingsOpen(false)}
        onChangeSection={setSettingsSection}
        onChangeDark={setDark}
        onChangePdfLongSide={handleChangePdfLongSide}
        onCheckUpdate={updater.checkUpdate}
        onInstallUpdate={updater.installUpdate}
      />
    </div>
  );
}
