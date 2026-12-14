import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  isTauriRuntime,
  pickDrawingFiles,
  pickDwgFiles,
  pickPdfFiles,
} from "./api";
import { BeamPanel } from "./components/BeamPanel";
import { DocumentTabBar } from "./components/DocumentTabBar";
import { DrawingCanvas } from "./components/DrawingCanvas";
import { DwgLayerPanel } from "./components/DwgLayerPanel";
import { InspectorDock, InspectorDragPill } from "./components/InspectorDock";
import { LeftSidebar, type SidebarTab } from "./components/LeftSidebar";
import { PaintPanel } from "./components/paint";
import { SettingsModal, type SettingsSection } from "./components/settings";
import { TopBar } from "./components/TopBar";
import { WallPanel } from "./components/WallPanel";
import { useAppUpdater } from "./hooks/useAppUpdater";
import {
  createEmptyBeamState,
  createEmptyWallState,
  useDocumentTabs,
} from "./hooks/document-tabs";
import { useInspectorLayout } from "./hooks/useInspectorLayout";
import { usePaint } from "./hooks/usePaint";
import type { ActiveDoc, RegionShape, Spot } from "./types";

const EMPTY_DOC: ActiveDoc = { kind: "none" };
const EMPTY_PAN = { x: 0, y: 0 };
const EMPTY_POINTS: Spot[] = [];
const EMPTY_HIDDEN_LAYERS = new Set<number>();

export default function App() {
  const isNative = isTauriRuntime();
  const [dark, setDark] = useState(false);
  const [tab, setTab] = useState<SidebarTab>("beam");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsSection, setSettingsSection] =
    useState<SettingsSection>("appearance");
  const [pdfLongSide, setPdfLongSide] = useState(2400);
  const [dwgFull, setDwgFull] = useState(false);
  const [paintShape, setPaintShape] = useState<RegionShape>("polygon");

  const workspaceRef = useRef<HTMLDivElement>(null);
  const updater = useAppUpdater(isNative);
  const inspector = useInspectorLayout(workspaceRef);

  const handleDocKindActivated = useCallback((kind: "pdf" | "dwg") => {
    setTab((prev) => {
      if (prev === "paint") return prev;
      if (kind === "dwg") return "dwg";
      return prev === "dwg" ? "beam" : prev;
    });
  }, []);

  const docs = useDocumentTabs(pdfLongSide, handleDocKindActivated);
  const active = docs.activeTab;

  // Sync dark mode class on root
  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
  }, [dark]);

  // Ctrl+W closes the active drawing tab (when modal is not open)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (settingsOpen) return;
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === "w") {
        if (!docs.activeTabId) return;
        e.preventDefault();
        docs.closeTab(docs.activeTabId);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [settingsOpen, docs.activeTabId, docs.closeTab]);

  const handleOpenPdf = useCallback(async () => {
    const paths = await pickPdfFiles();
    if (paths.length === 0) return;
    await docs.openPdfPaths(paths);
  }, [docs.openPdfPaths]);

  const handleOpenDwg = useCallback(async () => {
    const paths = await pickDwgFiles();
    if (paths.length === 0) return;
    await docs.openDwgPaths(paths);
  }, [docs.openDwgPaths]);

  const handleAddDrawing = useCallback(async () => {
    const paths = await pickDrawingFiles();
    if (paths.length === 0) return;
    await docs.openDrawingPaths(paths);
  }, [docs.openDrawingPaths]);

  const handleLoadDemo = useCallback(async () => {
    await docs.openPdfPaths(["DEMO://KET_CAU_TANG_02_12.pdf"]);
  }, [docs.openPdfPaths]);

  const handleSidebarUpdateClick = useCallback(async () => {
    if (updater.updateState.phase === "available") {
      const ok = await updater.installUpdate();
      if (!ok) {
        setSettingsSection("about");
        setSettingsOpen(true);
      }
      return;
    }
    setSettingsSection("about");
    setSettingsOpen(true);
  }, [updater.updateState.phase, updater.installUpdate]);

  const fallbackBeam = useMemo(
    () => createEmptyBeamState(docs.defaultColumns),
    [docs.defaultColumns]
  );
  const fallbackWall = useMemo(() => createEmptyWallState(), []);

  const doc = active?.doc ?? EMPTY_DOC;
  const pageIndex = active?.pageIndex ?? 0;
  const pdfDataUrl = active?.pdfDataUrl ?? null;
  const loadingDoc = active?.loading ?? false;
  const zoom = active?.zoom ?? 1;
  const pan = active?.pan ?? EMPTY_PAN;
  const drawingRegion = active?.drawingRegion ?? false;
  const regionPoints = active?.regionPoints ?? EMPTY_POINTS;
  const regionClosed = active?.regionClosed ?? false;
  const highlightSpot = active?.highlightSpot ?? null;
  const hiddenLayers = active?.hiddenLayers ?? EMPTY_HIDDEN_LAYERS;
  const beam = active?.beam ?? fallbackBeam;
  const wall = active?.wall ?? fallbackWall;

  const hasPdf = doc.kind === "pdf";
  const pageCount = hasPdf ? doc.info.pageCount : 0;
  const paint = usePaint(doc, regionClosed ? regionPoints : EMPTY_POINTS);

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
        onChangePage={docs.changePage}
        onZoomIn={() => docs.setZoom((z) => z * 1.25)}
        onZoomOut={() => docs.setZoom((z) => Math.max(1e-4, z / 1.25))}
        onFitView={docs.fitView}
        onToggleRegion={() => {
          if (drawingRegion) {
            docs.cancelRegion();
          } else {
            docs.startRegion(tab === "wall" || tab === "paint" ? tab : "beam");
          }
        }}
      />

      <main className="relative z-0 flex-1 flex min-h-0 overflow-hidden">
        {/* Left Activity Rail */}
        <LeftSidebar
          activeTab={tab}
          inspectorOpen={!inspector.collapsed}
          hasDwg={doc.kind === "dwg"}
          dwgLayerCount={doc.kind === "dwg" ? doc.data.layers.length : 0}
          settingsOpen={settingsOpen}
          updateState={updater.updateState}
          onSelectTab={(nextTab) => {
            if (nextTab === tab && !inspector.collapsed) {
              inspector.setCollapsed(true);
            } else {
              setTab(nextTab);
              inspector.setCollapsed(false);
            }
          }}
          onOpenSettings={() => setSettingsOpen(true)}
          onUpdateClick={handleSidebarUpdateClick}
        />

        {/* Workspace Frame with rounded inner top-left corner */}
        <div
          ref={workspaceRef}
          className={`relative z-0 flex-1 flex ${
            inspector.side === "left" ? "flex-row-reverse" : "flex-row"
          } min-w-0 min-h-0 overflow-hidden rounded-tl-xl border-t border-l border-slate-900/[0.08] dark:border-white/[0.08] bg-slate-50 dark:bg-slate-950`}
        >
          {/* Drawing Area: Slim 32px Multi-Document Tab Bar + Interactive Canvas */}
          <div className="relative flex-1 flex flex-col min-w-0 min-h-0 overflow-hidden">
            <DocumentTabBar
              tabs={docs.tabs}
              activeTabId={docs.activeTabId}
              onSelectTab={docs.selectTab}
              onCloseTab={docs.closeTab}
              onAddDrawing={handleAddDrawing}
            />

            <DrawingCanvas
              dwgFull={dwgFull}
              activeTabId={docs.activeTabId}
              doc={doc}
              pdfDataUrl={pdfDataUrl}
              loading={loadingDoc}
              zoom={zoom}
              pan={pan}
              drawingRegion={drawingRegion}
              rectRegion={active?.regionTarget === "paint" && paintShape === "rect"}
              picking={tab === "paint" && paint.picking}
              onPickPoint={paint.pickAt}
              painted={paint.visible ? paint.result : null}
              paintColours={paint.colours}
              regionPoints={regionPoints}
              regionClosed={regionClosed}
              highlightSpot={highlightSpot}
              hiddenLayers={hiddenLayers}
              dark={dark}
              onZoomChange={docs.setZoom}
              onPanChange={docs.setPan}
              onAddRegionPoint={docs.addRegionPoint}
              onCloseRegion={docs.closeRegion}
              onUndoRegionPoint={docs.undoRegionPoint}
              onCancelRegion={docs.cancelRegion}
              onOpenPdf={handleOpenPdf}
              onOpenDwg={handleOpenDwg}
              onLoadDemo={handleLoadDemo}
            />
          </div>

          {/* Dockable, Resizable & Collapsible Inspector Panel */}
          <InspectorDock
            tab={tab}
            side={inspector.side}
            width={inspector.width}
            collapsed={inspector.collapsed}
            hasDocTabs={docs.tabs.length > 0}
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
                  docs.clearRegion();
                  docs.runBeamScan();
                }}
                onStartRegionScan={() => docs.startRegion("beam")}
                onClearRegion={docs.clearRegion}
                onSelectSpot={(spot, label) =>
                  docs.setHighlightSpot({ spot, label })
                }
                onChangeScheduleRange={docs.setBeamScheduleRange}
                onCheckColumns={docs.checkBeamColumns}
                onToggleColumn={docs.toggleBeamColumn}
                onExportExcel={docs.exportBeam}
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
                onChangeDoorRange={docs.setWallDoorRange}
                onExportDoors={docs.exportDoors}
                onMeasureWholePage={() => {
                  docs.clearRegion();
                  docs.runWallMeasure();
                }}
                onStartRegionMeasure={() => docs.startRegion("wall")}
              />
            )}

            {tab === "dwg" && (
              <DwgLayerPanel
                dwgData={doc.kind === "dwg" ? doc.data : null}
                hiddenLayers={hiddenLayers}
                onToggleLayer={docs.toggleDwgLayer}
                onShowAllLayers={docs.showAllDwgLayers}
                onOpenDwg={handleOpenDwg}
              />
            )}

            {tab === "paint" && (
              <PaintPanel
                hasDwg={doc.kind === "dwg"}
                selecting={drawingRegion}
                hasRegion={regionClosed}
                shape={paintShape}
                paint={paint}
                onSelectRegion={(shape) => {
                  setPaintShape(shape);
                  docs.startRegion("paint");
                }}
                onCancelRegion={docs.cancelRegion}
                onClearRegion={docs.clearRegion}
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
        dwgFull={dwgFull}
        onChangeDwgFull={setDwgFull}
        appVersion={updater.appVersion}
        updateState={updater.updateState}
        onClose={() => setSettingsOpen(false)}
        onChangeSection={setSettingsSection}
        onChangeDark={setDark}
        onChangePdfLongSide={setPdfLongSide}
        onCheckUpdate={updater.checkUpdate}
        onInstallUpdate={updater.installUpdate}
      />
    </div>
  );
}
