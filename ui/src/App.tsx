import { getCurrentWebview } from "@tauri-apps/api/webview";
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
import { ExcelPanel } from "./components/ExcelPanel";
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
import { useLintelScan } from "./hooks/useLintelScan";
import { usePaint } from "./hooks/usePaint";
import { useWallMasonryExcel } from "./hooks/useWallMasonryExcel";
import { addXrefFolder } from "./api";
import type { ActiveDoc, PdfInfo, RegionShape, Spot } from "./types";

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
  const [autocadColours, setAutocadColours] = useState(() => localStorage.getItem("qsheet.autocadColours") === "1");
  const changeAutocadColours = (on: boolean) => {
    localStorage.setItem("qsheet.autocadColours", on ? "1" : "0");
    setAutocadColours(on);
  };
  const [paintShape, setPaintShape] = useState<RegionShape>("polygon");
  const [lintelShape, setLintelShape] = useState<RegionShape>("polygon");

  const workspaceRef = useRef<HTMLDivElement>(null);
  const updater = useAppUpdater(isNative);
  const inspector = useInspectorLayout(workspaceRef);

  const handleDocKindActivated = useCallback((kind: "pdf" | "dwg") => {
    setTab((prev) => {
      if (prev === "paint" || prev === "excel") return prev;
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

  useEffect(() => {
    if (!isNative) return;

    let disposed = false;
    const listener = getCurrentWebview()
      .onDragDropEvent(({ payload }) => {
        if (disposed || payload.type !== "drop") return;
        const paths = payload.paths.filter((path) => /\.(pdf|dwg)$/i.test(path));
        if (paths.length > 0) void docs.openDrawingPaths(paths);
      })
      .catch((error) => console.error("Không đăng ký được sự kiện thả bản vẽ", error));

    return () => {
      disposed = true;
      void listener
        .then((unlisten) => unlisten?.())
        .catch((error) => console.error("Không hủy được sự kiện thả bản vẽ", error));
    };
  }, [isNative, docs.openDrawingPaths]);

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
  // Drawings that refer to others which are not beside them show as bare linework.
  const [xrefDismissed, setXrefDismissed] = useState<string[]>([]);
  const [xrefBusy, setXrefBusy] = useState(false);
  const missingXrefs = doc.kind === "dwg" && !xrefDismissed.includes(doc.data.path) ? doc.data.missing : [];
  const chooseXrefFolder = async () => {
    if (doc.kind !== "dwg") return;
    setXrefBusy(true);
    try {
      if (await addXrefFolder()) await docs.reloadDwg(doc.data.path);
    } finally {
      setXrefBusy(false);
    }
  };

  const paintRegion =
    active?.regionTarget === "paint" && regionClosed ? regionPoints : EMPTY_POINTS;
  const activeTabIdForPaint = active?.id ?? null;
  const paint = usePaint(
    doc,
    paintRegion,
    docs.reloadDwg,
    docs.cancelRegion,
    () => {
      if (activeTabIdForPaint) docs.clearRegionForTab(activeTabIdForPaint, paintRegion);
    }
  );

  useEffect(() => {
    if (tab !== "paint") paint.cancelPicking();
  }, [tab, paint.cancelPicking]);
  const openPdfs = useMemo<PdfInfo[]>(
    () =>
      docs.tabs.flatMap((t) => (t.doc.kind === "pdf" ? [t.doc.info] : [])),
    [docs.tabs]
  );
  const activePdf = doc.kind === "pdf" ? doc.info : null;
  const wallMasonry = useWallMasonryExcel(openPdfs, activePdf);
  const lintelRegion =
    active?.regionTarget === "lintel" && regionClosed ? regionPoints : EMPTY_POINTS;
  const lintel = useLintelScan(doc, lintelRegion, wallMasonry.workbookPath, openPdfs);

  // Hydrate Step 2 ("Lanh tô" & "Bổ trụ") whenever the user resumes an existing masonry workbook.
  useEffect(() => {
    const resumed = wallMasonry.resumedStep2;
    if (!resumed) return;
    lintel.loadFromWorkbook(resumed.workbookName, resumed.lintels, resumed.pilasters);
  }, [wallMasonry.resumedStep2, lintel.loadFromWorkbook]);

  const historyAvailable = !settingsOpen && !loadingDoc;
  const canUndo = historyAvailable && (drawingRegion ? regionPoints.length > 0 : !paint.busy && paint.canUndo);
  const canRedo = historyAvailable && !drawingRegion && !paint.busy && paint.canRedo;
  const undo = drawingRegion ? docs.undoRegionPoint : paint.undo;

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      const key = e.key.toLowerCase();
      if (key === "z" || key === "y") {
        if (e.defaultPrevented ||
          (e.target instanceof HTMLElement && e.target.closest("input, textarea, select, [contenteditable]"))) return;
        const redo = key === "y" || e.shiftKey;
        if (redo ? !canRedo : !canUndo) return;
        e.preventDefault();
        if (!e.repeat) {
          if (redo) paint.redo();
          else undo();
        }
        return;
      }
      if (key !== "s") return;
      e.preventDefault();
      if (!settingsOpen && !e.repeat) paint.save(e.shiftKey);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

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
        onSave={() => paint.save()}
        canUndo={canUndo}
        canRedo={canRedo}
        onUndo={undo}
        onRedo={paint.redo}
        onChangePage={docs.changePage}
        onZoomIn={() => docs.setZoom((z) => z * 1.25)}
        onZoomOut={() => docs.setZoom((z) => Math.max(1e-4, z / 1.25))}
        onFitView={docs.fitView}
        onToggleRegion={() => {
          if (drawingRegion) {
            docs.cancelRegion();
          } else if (tab === "excel") {
            paint.cancelPicking();
            lintel.arm();
            docs.startRegion("lintel");
          } else {
            paint.cancelPicking();
            docs.startRegion(tab === "wall" || tab === "paint" ? tab : "beam");
          }
        }}
      />

      {missingXrefs.length > 0 && doc.kind === "dwg" && (
        <div
          role="status"
          className="fixed top-12 left-1/2 -translate-x-1/2 z-40 max-w-[80vw] flex items-center gap-3 px-3 py-2 rounded-lg bg-amber-50 text-amber-900 dark:bg-amber-950 dark:text-amber-100 border border-amber-300/60 dark:border-amber-700/60 text-xs shadow-lg"
        >
          <span title={missingXrefs.join(", ")}>
            Thiếu {missingXrefs.length} bản vẽ tham chiếu (xref) nên chưa thấy nền kiến trúc.
          </span>
          <button
            type="button"
            disabled={xrefBusy}
            onClick={chooseXrefFolder}
            className="shrink-0 h-7 px-2.5 rounded-md bg-[#1E3A8A] text-white font-medium cursor-pointer disabled:opacity-60"
          >
            {xrefBusy ? "Đang đọc lại…" : "Chọn thư mục xref…"}
          </button>
          <button
            type="button"
            aria-label="Ẩn thông báo"
            onClick={() => setXrefDismissed((all) => [...all, doc.data.path])}
            className="shrink-0 cursor-pointer"
          >
            ✕
          </button>
        </div>
      )}

      {/* The paint panel shows its own messages; elsewhere they appear here. */}
      {paint.message && tab !== "paint" && (
        <div
          role="status"
          className="fixed bottom-4 left-1/2 -translate-x-1/2 z-50 max-w-[80vw] px-3 py-2 rounded-lg bg-slate-900 text-white dark:bg-slate-100 dark:text-slate-900 text-xs break-all shadow-lg"
        >
          {paint.message}
        </div>
      )}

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
              autocadColours={autocadColours}
              activeTabId={docs.activeTabId}
              doc={doc}
              pdfDataUrl={pdfDataUrl}
              loading={loadingDoc}
              zoom={zoom}
              pan={pan}
              drawingRegion={drawingRegion}
              rectRegion={
                (active?.regionTarget === "paint" && paintShape === "rect") ||
                (active?.regionTarget === "lintel" && lintelShape === "rect")
              }
              picking={
                (tab === "paint" && paint.picking) ||
                (tab === "excel" && lintel.pickingGroupId !== null)
              }
              onPickPoint={
                tab === "excel" && lintel.pickingGroupId !== null
                  ? lintel.pickAt
                  : paint.pickAt
              }
              painted={paint.result}
              paintVisible={paint.visible}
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
                selecting={drawingRegion && active?.regionTarget === "paint"}
                hasRegion={regionClosed && active?.regionTarget === "paint"}
                shape={paintShape}
                paint={paint}
                onSelectRegion={(shape) => {
                  paint.cancelPicking();
                  setPaintShape(shape);
                  docs.startRegion("paint");
                }}
                onCancelRegion={docs.cancelRegion}
                onClearRegion={docs.clearRegion}
              />
            )}

            {tab === "excel" && (
              <ExcelPanel
                openPdfs={openPdfs}
                wallMasonry={wallMasonry}
                dwgName={doc.kind === "dwg" ? doc.data.name : null}
                hasDwg={doc.kind === "dwg"}
                lintelScan={lintel}
                lintelShape={lintelShape}
                selectingLintel={drawingRegion && active?.regionTarget === "lintel"}
                hasLintelRegion={active?.regionTarget === "lintel" && regionClosed}
                onSelectLintelRegion={(shape) => {
                  setLintelShape(shape);
                  lintel.arm();
                  docs.startRegion("lintel");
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
        autocadColours={autocadColours}
        onChangeAutocadColours={changeAutocadColours}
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
