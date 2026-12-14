import { useCallback, useEffect, useState } from "react";
import { Eye, EyeOff, Layers, LayoutGrid, Ruler } from "lucide-react";
import {
  DEFAULT_COLUMNS,
  checkScheduleColumns,
  exportBeamExcel,
  exportDoorsExcel,
  isTauriRuntime,
  listBeamColumns,
  measureWalls,
  openPdfInfo,
  pickDwgFile,
  pickPdfFile,
  pickSaveExcel,
  readDwgFile,
  renderPdfPage,
  scanBeamCodes,
} from "./api";
import { BeamPanel } from "./components/BeamPanel";
import { DrawingCanvas } from "./components/DrawingCanvas";
import { LeftSidebar, type SidebarTab } from "./components/LeftSidebar";
import { SettingsModal } from "./components/SettingsModal";
import { TopBar } from "./components/TopBar";
import { WallPanel } from "./components/WallPanel";
import type {
  ActiveDoc,
  BeamCode,
  ColumnMeta,
  ExportBeamResult,
  ExportDoorsResult,
  RegionTarget,
  Spot,
  WallMeasureResult,
} from "./types";

export default function App() {
  const isNative = isTauriRuntime();
  const [dark, setDark] = useState(false);
  const [tab, setTab] = useState<SidebarTab>("beam");
  const [settingsOpen, setSettingsOpen] = useState(false);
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
  const [highlightSpot, setHighlightSpot] = useState<{ spot: Spot; label: string } | null>(null);

  // DWG layer visibility
  const [hiddenLayers, setHiddenLayers] = useState<Set<number>>(new Set());

  // Beam / Steel schedule state
  const [codes, setCodes] = useState<BeamCode[]>([]);
  const [inRegion, setInRegion] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [scheduleRange, setScheduleRange] = useState<[number, number]>([1, 1]);
  const [columns, setColumns] = useState<ColumnMeta[]>(DEFAULT_COLUMNS);
  const [ticked, setTicked] = useState<boolean[]>(() => DEFAULT_COLUMNS.map(() => true));
  const [schedulePages, setSchedulePages] = useState<number[] | null>(null);
  const [checkingCols, setCheckingCols] = useState(false);
  const [exportingBeam, setExportingBeam] = useState(false);
  const [beamResult, setBeamResult] = useState<ExportBeamResult | null>(null);
  const [beamError, setBeamError] = useState<string | null>(null);

  // Wall & Doors state
  const [doorRange, setDoorRange] = useState<[number, number]>([1, 1]);
  const [exportingDoors, setExportingDoors] = useState(false);
  const [doorResult, setDoorResult] = useState<ExportDoorsResult | null>(null);
  const [measuringWalls, setMeasuringWalls] = useState(false);
  const [wallResult, setWallResult] = useState<WallMeasureResult | null>(null);
  const [wallError, setWallError] = useState<string | null>(null);

  // Load real column names from Rust on mount
  useEffect(() => {
    listBeamColumns()
      .then((cols) => {
        setColumns(cols);
        setTicked(cols.map(() => true));
      })
      .catch(() => {});
  }, []);

  // Sync dark mode class on root
  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
  }, [dark]);

  const loadPdfAt = useCallback(async (path: string) => {
    setLoadingDoc(true);
    setBeamError(null);
    setWallError(null);
    try {
      const info = await openPdfInfo(path);
      setDoc({ kind: "pdf", info });
      setPageIndex(0);
      setScheduleRange([1, info.pageCount]);
      setDoorRange([1, Math.min(info.pageCount, 3)]);
      setCodes([]);
      setSchedulePages(null);
      setBeamResult(null);
      setDoorResult(null);
      setWallResult(null);
      setRegionPoints([]);
      setRegionClosed(false);
      setDrawingRegion(false);
      setHighlightSpot(null);
      setZoom(1);
      setFitSignal((v) => v + 1);
      if (tab === "dwg") setTab("beam");

      const page = await renderPdfPage(path, 0, pdfLongSide);
      setPdfDataUrl(page.dataUrl);
    } catch (e) {
      setBeamError(String(e));
    } finally {
      setLoadingDoc(false);
    }
  }, [tab, pdfLongSide]);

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
    setBeamError(null);
    try {
      const data = await readDwgFile(path);
      setDoc({ kind: "dwg", data });
      setPdfDataUrl(null);
      setHiddenLayers(new Set());
      setDrawingRegion(false);
      setRegionPoints([]);
      setRegionClosed(false);
      setHighlightSpot(null);
      setZoom(1);
      setFitSignal((v) => v + 1);
      setTab("dwg");
    } catch (e) {
      setBeamError(String(e));
    } finally {
      setLoadingDoc(false);
    }
  }, []);

  const handleChangePage = useCallback(
    async (nextIndex: number) => {
      if (doc.kind !== "pdf") return;
      if (nextIndex < 0 || nextIndex >= doc.info.pageCount) return;
      setPageIndex(nextIndex);
      setLoadingDoc(true);
      setRegionPoints([]);
      setRegionClosed(false);
      setDrawingRegion(false);
      setHighlightSpot(null);
      try {
        const page = await renderPdfPage(doc.info.path, nextIndex, pdfLongSide);
        setPdfDataUrl(page.dataUrl);
      } catch (e) {
        setBeamError(String(e));
      } finally {
        setLoadingDoc(false);
      }
    },
    [doc, pdfLongSide]
  );

  const handleChangePdfLongSide = useCallback(
    async (nextLongSide: number) => {
      setPdfLongSide(nextLongSide);
      if (doc.kind !== "pdf") return;
      setLoadingDoc(true);
      try {
        const page = await renderPdfPage(doc.info.path, pageIndex, nextLongSide);
        setPdfDataUrl(page.dataUrl);
      } catch (e) {
        setBeamError(String(e));
      } finally {
        setLoadingDoc(false);
      }
    },
    [doc, pageIndex]
  );

  const runBeamScan = useCallback(
    async (polygon?: Spot[]) => {
      if (doc.kind !== "pdf") return;
      setScanning(true);
      setBeamError(null);
      setBeamResult(null);
      try {
        const found = await scanBeamCodes(doc.info.path, pageIndex, polygon);
        setCodes(found);
        setInRegion(Boolean(polygon && polygon.length >= 3));
        if (found.length === 0) {
          setBeamError(
            `Trang ${pageIndex + 1}${polygon ? " (trong vùng)" : ""}: không thấy mã dạng D3.40-D1`
          );
        }
      } catch (e) {
        setBeamError(String(e));
      } finally {
        setScanning(false);
      }
    },
    [doc, pageIndex]
  );

  const runWallMeasure = useCallback(
    async (polygon?: Spot[]) => {
      if (doc.kind !== "pdf") return;
      setMeasuringWalls(true);
      setWallError(null);
      try {
        const res = await measureWalls(doc.info.path, pageIndex + 1, polygon);
        setWallResult(res);
      } catch (e) {
        setWallError(String(e));
      } finally {
        setMeasuringWalls(false);
      }
    },
    [doc, pageIndex]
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
      runBeamScan(regionPoints);
    } else {
      runWallMeasure(regionPoints);
    }
  }, [regionPoints, regionTarget, runBeamScan, runWallMeasure]);

  const handleCheckColumns = useCallback(async () => {
    if (doc.kind !== "pdf") return;
    setCheckingCols(true);
    setBeamError(null);
    try {
      const checked = await checkScheduleColumns(doc.info.path, scheduleRange[0], scheduleRange[1]);
      setSchedulePages(checked.pages);
      setColumns(checked.columns);
      setTicked(checked.columns.map((c) => c.available));
      if (checked.pages.length === 0) {
        setBeamError(`Không thấy bảng thống kê thép trong khoảng trang ${scheduleRange[0]}–${scheduleRange[1]}`);
      }
    } catch (e) {
      setBeamError(String(e));
    } finally {
      setCheckingCols(false);
    }
  }, [doc, scheduleRange]);

  const handleExportBeam = useCallback(async () => {
    if (doc.kind !== "pdf" || codes.length === 0) return;
    const output = await pickSaveExcel("BANG_THONG_KE_COT_THEP.xlsx");
    if (!output) return;
    setExportingBeam(true);
    setBeamError(null);
    setBeamResult(null);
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
      setBeamResult(res);
    } catch (e) {
      setBeamError(String(e));
    } finally {
      setExportingBeam(false);
    }
  }, [doc, codes, schedulePages, scheduleRange, ticked]);

  const handleExportDoors = useCallback(async () => {
    if (doc.kind !== "pdf") return;
    const output = await pickSaveExcel("DATA_CUA.xlsx");
    if (!output) return;
    setExportingDoors(true);
    setWallError(null);
    setDoorResult(null);
    try {
      const res = await exportDoorsExcel(doc.info.path, doorRange[0], doorRange[1], output);
      setDoorResult(res);
    } catch (e) {
      setWallError(String(e));
    } finally {
      setExportingDoors(false);
    }
  }, [doc, doorRange]);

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
          hasDwg={doc.kind === "dwg"}
          dwgLayerCount={doc.kind === "dwg" ? doc.data.layers.length : 0}
          settingsOpen={settingsOpen}
          onSelectTab={setTab}
          onOpenSettings={() => setSettingsOpen(true)}
        />

        {/* Workspace Frame with rounded inner top-left corner */}
        <div className="flex-1 flex min-w-0 min-h-0 overflow-hidden rounded-tl-xl border-t border-l border-slate-900/[0.08] dark:border-white/[0.08] bg-slate-50 dark:bg-slate-950">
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
          onAddRegionPoint={(spot) => setRegionPoints((pts) => [...pts, spot])}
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

        {/* Right Inspector Panel */}
        <aside className="w-[368px] shrink-0 flex flex-col bg-slate-50 dark:bg-slate-900 border-l border-slate-900/[0.08] dark:border-white/[0.08] min-h-0">
          {/* Active Section Header */}
          <div className="h-10 shrink-0 px-4 flex items-center justify-between border-b border-slate-900/[0.08] dark:border-white/[0.08] bg-white dark:bg-slate-900">
            <div className="flex items-center gap-2 text-[13px] font-semibold text-slate-900 dark:text-slate-100">
              {tab === "beam" && (
                <>
                  <LayoutGrid className="w-4 h-4 text-slate-500 dark:text-slate-400 shrink-0" strokeWidth={1.5} />
                  <span>Thép dầm</span>
                </>
              )}
              {tab === "wall" && (
                <>
                  <Ruler className="w-4 h-4 text-slate-500 dark:text-slate-400 shrink-0" strokeWidth={1.5} />
                  <span>Tường &amp; Cửa</span>
                </>
              )}
              {tab === "dwg" && (
                <>
                  <Layers className="w-4 h-4 text-slate-500 dark:text-slate-400 shrink-0" strokeWidth={1.5} />
                  <span>Layer DWG</span>
                </>
              )}
            </div>
            {tab === "dwg" && doc.kind === "dwg" && (
              <span className="text-xs font-mono tabular-nums text-slate-500 dark:text-slate-400">
                {doc.data.layers.length} lớp
              </span>
            )}
          </div>

          {/* Tab Body */}
          <div className="flex-1 overflow-y-auto">
            {tab === "beam" && (
              <BeamPanel
                hasPdf={hasPdf}
                pageCount={pageCount}
                currentPage={pageIndex}
                codes={codes}
                inRegion={inRegion}
                scanning={scanning}
                regionActive={drawingRegion || regionClosed}
                scheduleRange={scheduleRange}
                columns={columns}
                ticked={ticked}
                schedulePages={schedulePages}
                checkingCols={checkingCols}
                exporting={exportingBeam}
                exportResult={beamResult}
                error={beamError}
                onScanPage={() => {
                  setRegionPoints([]);
                  setRegionClosed(false);
                  setDrawingRegion(false);
                  runBeamScan();
                }}
                onStartRegionScan={() => startRegionFor("beam")}
                onClearRegion={() => {
                  setRegionPoints([]);
                  setRegionClosed(false);
                  setDrawingRegion(false);
                }}
                onSelectSpot={(spot, label) => setHighlightSpot({ spot, label })}
                onChangeScheduleRange={setScheduleRange}
                onCheckColumns={handleCheckColumns}
                onToggleColumn={(idx) =>
                  setTicked((prev) => prev.map((v, i) => (i === idx ? !v : v)))
                }
                onExportExcel={handleExportBeam}
              />
            )}

            {tab === "wall" && (
              <WallPanel
                hasPdf={hasPdf}
                pageCount={pageCount}
                currentPage={pageIndex}
                doorRange={doorRange}
                exportingDoors={exportingDoors}
                doorResult={doorResult}
                measuringWalls={measuringWalls}
                wallResult={wallResult}
                error={wallError}
                onChangeDoorRange={setDoorRange}
                onExportDoors={handleExportDoors}
                onMeasureWholePage={() => {
                  setRegionPoints([]);
                  setRegionClosed(false);
                  setDrawingRegion(false);
                  runWallMeasure();
                }}
                onStartRegionMeasure={() => startRegionFor("wall")}
              />
            )}

            {tab === "dwg" && (
              doc.kind === "dwg" ? (
                <div className="p-4 space-y-3">
                  <div className="rounded-xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900/60 p-3.5">
                    <div className="flex items-center justify-between mb-2">
                      <h2 className="text-xs font-semibold text-slate-600 dark:text-slate-300">
                        Quản lý Layer DWG
                      </h2>
                      <button
                        type="button"
                        onClick={() => setHiddenLayers(new Set())}
                        className="text-xs font-medium text-[#1E3A8A] dark:text-[#60a5fa] hover:underline cursor-pointer"
                      >
                        Hiện tất cả
                      </button>
                    </div>
                    <div className="space-y-1 max-h-[420px] overflow-y-auto pr-1">
                      {doc.data.layers.map((layerName, idx) => {
                        const hidden = hiddenLayers.has(idx);
                        return (
                          <button
                            key={`${idx}-${layerName}`}
                            type="button"
                            onClick={() =>
                              setHiddenLayers((prev) => {
                                const next = new Set(prev);
                                if (next.has(idx)) next.delete(idx);
                                else next.add(idx);
                                return next;
                              })
                            }
                            className={`w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg text-xs transition-colors cursor-pointer ${
                              hidden
                                ? "opacity-45 bg-slate-100 dark:bg-slate-800/40"
                                : "bg-slate-50 hover:bg-slate-100 dark:bg-slate-800/80 dark:hover:bg-slate-800"
                            }`}
                          >
                            <span className="font-mono truncate">{layerName}</span>
                            {hidden ? (
                              <EyeOff className="w-4 h-4 text-slate-400 shrink-0" strokeWidth={1.5} />
                            ) : (
                              <Eye className="w-4 h-4 text-slate-600 dark:text-slate-300 shrink-0" strokeWidth={1.5} />
                            )}
                          </button>
                        );
                      })}
                    </div>
                    {doc.data.missing.length > 0 && (
                      <p className="mt-3 text-xs text-amber-600 dark:text-amber-400">
                        Thiếu xref: {doc.data.missing.join(", ")}
                      </p>
                    )}
                  </div>
                </div>
              ) : (
                <div className="p-4">
                  <div className="rounded-xl border border-slate-900/[0.08] dark:border-white/[0.08] bg-white dark:bg-slate-900/60 p-5 text-center space-y-3">
                    <div className="w-9 h-9 mx-auto rounded-lg bg-slate-100 dark:bg-slate-800 grid place-items-center text-slate-500 dark:text-slate-400">
                      <Layers className="w-4 h-4" strokeWidth={1.5} />
                    </div>
                    <div className="space-y-1">
                      <p className="text-[13px] font-medium text-slate-900 dark:text-slate-100">
                        Chưa mở bản vẽ DWG
                      </p>
                      <p className="text-xs text-slate-500 dark:text-slate-400">
                        Mở tệp DWG để xem và bật tắt từng lớp bản vẽ
                      </p>
                    </div>
                    <button
                      type="button"
                      onClick={handleOpenDwg}
                      className="inline-flex items-center justify-center h-8 px-3 rounded-lg text-xs font-medium bg-[#1E3A8A] text-white hover:bg-[#1e3a8a]/90 dark:bg-[#2563eb] dark:hover:bg-[#1d4ed8] transition-colors duration-150 cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50"
                    >
                      Mở DWG
                    </button>
                  </div>
                </div>
              )
            )}
          </div>
        </aside>
        </div>
      </main>

      <SettingsModal
        open={settingsOpen}
        dark={dark}
        isNative={isNative}
        pdfLongSide={pdfLongSide}
        onClose={() => setSettingsOpen(false)}
        onChangeDark={setDark}
        onChangePdfLongSide={handleChangePdfLongSide}
      />
    </div>
  );
}
