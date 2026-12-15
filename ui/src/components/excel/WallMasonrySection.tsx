import { useCallback, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  AlertTriangle,
  BrickWall,
  ChevronDown,
  FileSpreadsheet,
  FolderOpen,
  Loader2,
  RotateCcw,
} from "lucide-react";
import type { LintelScan } from "../../hooks/useLintelScan";
import type { WallMasonryExcel } from "../../hooks/useWallMasonryExcel";
import type { PdfInfo, RegionShape } from "../../types";
import { WallMasonryDoorStep } from "./WallMasonryDoorStep";
import { WallMasonryLintelStep } from "./WallMasonryLintelStep";
import { WallMasonryWallStep } from "./WallMasonryWallStep";

const FOCUS_RING =
  "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50";

interface WallMasonrySectionProps {
  openPdfs: PdfInfo[];
  masonry: WallMasonryExcel;
  dwgName: string | null;
  hasDwg: boolean;
  lintelScan: LintelScan;
  lintelShape: RegionShape;
  selectingLintel: boolean;
  hasLintelRegion: boolean;
  onSelectLintelRegion: (shape: RegionShape) => void;
  onCancelRegion: () => void;
  onClearRegion: () => void;
}

export function WallMasonrySection({
  openPdfs,
  masonry,
  dwgName,
  hasDwg,
  lintelScan,
  lintelShape,
  selectingLintel,
  hasLintelRegion,
  onSelectLintelRegion,
  onCancelRegion,
  onClearRegion,
}: WallMasonrySectionProps) {
  const [open, setOpen] = useState(true);
  const [step1Open, setStep1Open] = useState(true);
  const [step2Open, setStep2Open] = useState(false);
  const [step3Open, setStep3Open] = useState(false);
  const [confirmResetOpen, setConfirmResetOpen] = useState(false);
  const [resetKey, setResetKey] = useState(0);

  const hasDoors = (masonry.doorData?.count ?? 0) > 0;
  const step2Ready =
    hasDoors || lintelScan.rows.length > 0 || lintelScan.pilasterRows.length > 0;
  const prevHasDoorsRef = useRef(hasDoors);

  const wallSymbolCount = lintelScan.wallGroups.reduce(
    (sum, g) => sum + g.symbols.length,
    0
  );
  const hasCustomWallGroups =
    lintelScan.wallGroups.length !== 2 ||
    lintelScan.wallGroups[0]?.code !== "TNN" ||
    lintelScan.wallGroups[1]?.code !== "TNT" ||
    wallSymbolCount > 0;

  const hasMeaningfulData =
    masonry.doorData !== null ||
    masonry.workbookPath !== null ||
    masonry.workbookName !== null ||
    lintelScan.rows.length > 0 ||
    lintelScan.pilasterRows.length > 0 ||
    lintelScan.hasScannedFloorHeights ||
    hasCustomWallGroups;

  const hasAnyResettableState =
    hasMeaningfulData ||
    masonry.doorError !== null ||
    masonry.resumeError !== null ||
    lintelScan.error !== null ||
    lintelScan.floorHeightError !== null ||
    lintelScan.exportError !== null ||
    lintelScan.status === "scanning" ||
    lintelScan.status === "done" ||
    lintelScan.status === "error" ||
    hasLintelRegion ||
    selectingLintel;

  const performReset = useCallback(() => {
    setConfirmResetOpen(false);
    if (selectingLintel) onCancelRegion();
    if (hasLintelRegion) onClearRegion();
    masonry.resetAll();
    lintelScan.resetAll();
    setStep1Open(true);
    setStep2Open(false);
    setStep3Open(false);
    setResetKey((k) => k + 1);
  }, [selectingLintel, hasLintelRegion, onCancelRegion, onClearRegion, masonry, lintelScan]);

  const handleRequestReset = useCallback(() => {
    if (!hasAnyResettableState) return;
    if (hasMeaningfulData) {
      setConfirmResetOpen(true);
    } else {
      performReset();
    }
  }, [hasAnyResettableState, hasMeaningfulData, performReset]);

  // Esc closes the confirmation dialog without clearing data.
  useEffect(() => {
    if (!confirmResetOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setConfirmResetOpen(false);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [confirmResetOpen]);

  const dataSummaryItems: string[] = [];
  if (masonry.workbookName) {
    dataSummaryItems.push(`File Excel đang mở: ${masonry.workbookName}`);
  }
  if (masonry.doorData) {
    dataSummaryItems.push(`Bước 1: ${masonry.doorData.count} mã cửa đã lấy`);
  }
  if (lintelScan.rows.length > 0 || lintelScan.pilasterRows.length > 0) {
    const parts: string[] = [];
    if (lintelScan.rows.length > 0) parts.push(`${lintelScan.rows.length} dòng Lanh tô`);
    if (lintelScan.pilasterRows.length > 0) {
      parts.push(`${lintelScan.pilasterRows.length} dòng Bổ trụ`);
    }
    const floorsSuffix =
      lintelScan.floorGroups.length > 0
        ? ` (${lintelScan.floorGroups.map((f) => f.label).join(", ")})`
        : "";
    dataSummaryItems.push(`Bước 2: ${parts.join(" · ")}${floorsSuffix}`);
  }
  if (lintelScan.hasScannedFloorHeights) {
    dataSummaryItems.push("Cao tầng đã quét cho Bổ trụ");
  }
  if (hasCustomWallGroups) {
    dataSummaryItems.push(
      wallSymbolCount > 0
        ? `Cấu hình mã tường (${wallSymbolCount} ký hiệu đã chọn)`
        : "Cấu hình mã tường đã chỉnh sửa"
    );
  }

  // Automatically reveal Step 2 (lintel) once Step 1 completes with doors.
  useEffect(() => {
    if (hasDoors && !prevHasDoorsRef.current) {
      setStep2Open(true);
    }
    prevHasDoorsRef.current = hasDoors;
  }, [hasDoors]);

  // Jump to the step the resumed workbook left off at.
  useEffect(() => {
    if (masonry.resumeToken === 0) return;
    const step = masonry.resumeStep ?? 1;
    setStep1Open(step <= 1);
    setStep2Open(step === 2);
    setStep3Open(step >= 3);
  }, [masonry.resumeToken, masonry.resumeStep]);

  return (
    <section className="rounded-xl border border-slate-900/[0.08] dark:border-white/[0.08] bg-white dark:bg-slate-900/60 overflow-hidden">
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        aria-expanded={open}
        className="w-full h-10 px-3.5 flex items-center justify-between gap-2 text-left hover:bg-slate-50 dark:hover:bg-slate-800/50 transition-colors duration-150 cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50"
      >
        <span className="flex items-center gap-2 min-w-0">
          <BrickWall
            className="w-4 h-4 text-[#1E3A8A] dark:text-[#60a5fa] shrink-0"
            strokeWidth={1.5}
          />
          <span className="text-[13px] font-semibold text-slate-900 dark:text-slate-100 truncate">
            Khối lượng tường xây
          </span>
        </span>
        <ChevronDown
          className={`w-4 h-4 text-slate-400 dark:text-slate-500 shrink-0 transition-transform duration-150 ${
            open ? "rotate-0" : "-rotate-90"
          }`}
          strokeWidth={1.5}
        />
      </button>

      {open && (
        <div className="divide-y divide-slate-900/[0.06] dark:divide-white/[0.06] border-t border-slate-900/[0.06] dark:border-white/[0.06]">
          <div className="px-3.5 py-3">
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={masonry.resumeFromExcel}
                disabled={masonry.resuming}
                className={`flex-1 min-w-0 h-9 px-3 inline-flex items-center justify-center gap-2 rounded-lg text-xs font-semibold border border-slate-900/[0.12] dark:border-white/[0.12] text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-45 cursor-pointer disabled:cursor-default transition-colors duration-150 ${FOCUS_RING}`}
              >
                {masonry.resuming ? (
                  <>
                    <Loader2
                      className="w-3.5 h-3.5 shrink-0 animate-spin"
                      strokeWidth={1.5}
                    />
                    <span className="truncate">Đang đọc file…</span>
                  </>
                ) : (
                  <>
                    <FolderOpen className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
                    <span className="truncate">Mở file đang làm dở</span>
                  </>
                )}
              </button>

              <button
                type="button"
                onClick={handleRequestReset}
                disabled={!hasAnyResettableState}
                title={
                  hasAnyResettableState
                    ? "Làm sạch toàn bộ dữ liệu Khối lượng tường xây"
                    : "Chưa có dữ liệu để làm sạch"
                }
                aria-label="Làm sạch dữ liệu Khối lượng tường xây"
                className={`shrink-0 h-9 px-2.5 inline-flex items-center justify-center gap-1.5 rounded-lg text-xs font-semibold border border-slate-900/[0.12] dark:border-white/[0.12] text-slate-600 dark:text-slate-300 hover:border-rose-300 hover:bg-rose-50 hover:text-rose-700 dark:hover:border-rose-800 dark:hover:bg-rose-950/40 dark:hover:text-rose-300 disabled:opacity-40 disabled:hover:border-slate-900/[0.12] disabled:hover:bg-transparent disabled:hover:text-slate-600 dark:disabled:hover:border-white/[0.12] dark:disabled:hover:text-slate-300 cursor-pointer disabled:cursor-default transition-colors duration-150 ${FOCUS_RING}`}
              >
                <RotateCcw className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
                <span>Làm sạch</span>
              </button>
            </div>

            {masonry.workbookName && (
              <div className="mt-2 flex items-start gap-1.5 text-[11px] text-slate-500 dark:text-slate-400">
                <FileSpreadsheet
                  className="w-3.5 h-3.5 shrink-0 mt-px"
                  strokeWidth={1.5}
                />
                <span className="min-w-0 break-words">
                  {masonry.workbookName}
                  {lintelScan.floorGroups.length > 0 ? (
                    <span className="text-emerald-700 dark:text-emerald-400">
                      {` · đã có ${lintelScan.floorGroups
                        .map((f) => f.label)
                        .join(", ")} (${lintelScan.totalFloorCount} tầng)`}
                    </span>
                  ) : (
                    masonry.resumeStep !== null &&
                    masonry.resumeStep > 1 && (
                      <span className="text-slate-400 dark:text-slate-500">
                        {` · đã xong Bước ${masonry.resumeStep - 1} → tiếp Bước ${masonry.resumeStep}`}
                      </span>
                    )
                  )}
                </span>
              </div>
            )}

            {masonry.resumeError && (
              <div className="mt-2 flex items-start gap-2 p-2.5 rounded-lg bg-rose-50 dark:bg-rose-950/40 border border-rose-200 dark:border-rose-900 text-xs text-rose-700 dark:text-rose-300">
                <AlertTriangle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                <span className="break-words">{masonry.resumeError}</span>
              </div>
            )}
          </div>

          <div className="px-3.5 py-3">
            <WallMasonryDoorStep
              openPdfs={openPdfs}
              masonry={masonry}
              expanded={step1Open}
              onToggle={() => setStep1Open((v) => !v)}
              onContinue={() => {
                setStep1Open(false);
                setStep2Open(true);
              }}
            />
          </div>

          <div className="px-3.5 py-3">
            <WallMasonryLintelStep
              ready={step2Ready}
              expanded={step2Open}
              onToggle={() => setStep2Open((v) => !v)}
              openPdfs={openPdfs}
              dwgName={dwgName}
              hasDwg={hasDwg}
              scan={lintelScan}
              shape={lintelShape}
              selecting={selectingLintel}
              hasRegion={hasLintelRegion}
              onSelectRegion={onSelectLintelRegion}
              onCancelRegion={onCancelRegion}
              onClearRegion={onClearRegion}
            />
          </div>

          <div className="px-3.5 py-3">
            <WallMasonryWallStep
              key={resetKey}
              ready={hasDoors}
              expanded={step3Open}
              onToggle={() => setStep3Open((v) => !v)}
            />
          </div>
        </div>
      )}

      {confirmResetOpen &&
        createPortal(
          <div
            role="dialog"
            aria-modal="true"
            aria-labelledby="qsheet-reset-masonry-title"
            className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/35 dark:bg-slate-950/60"
            onMouseDown={(e) => {
              if (e.target === e.currentTarget) setConfirmResetOpen(false);
            }}
          >
            <div className="animate-menu-enter w-full max-w-[380px] rounded-2xl bg-white dark:bg-slate-900 border border-slate-900/[0.08] dark:border-white/[0.08] shadow-[0_20px_50px_rgba(0,0,0,0.16)] dark:shadow-none overflow-hidden">
              <div className="p-5 space-y-3">
                <div className="flex items-start gap-3">
                  <div className="w-9 h-9 rounded-full shrink-0 grid place-items-center bg-rose-50 text-rose-600 dark:bg-rose-950/50 dark:text-rose-400">
                    <AlertTriangle className="w-4 h-4" strokeWidth={1.75} />
                  </div>
                  <div className="min-w-0 space-y-1">
                    <h2
                      id="qsheet-reset-masonry-title"
                      className="text-sm font-semibold text-slate-900 dark:text-slate-100"
                    >
                      Làm sạch dữ liệu?
                    </h2>
                    <p className="text-xs leading-relaxed text-slate-600 dark:text-slate-300">
                      Bạn có chắc chắn muốn xoá toàn bộ dữ liệu đang làm trong phần{" "}
                      <span className="font-semibold text-slate-800 dark:text-slate-100">
                        Khối lượng tường xây
                      </span>{" "}
                      không? File Excel đã lưu trên máy sẽ không bị ảnh hưởng.
                    </p>
                  </div>
                </div>

                {dataSummaryItems.length > 0 && (
                  <ul className="rounded-lg bg-slate-50 dark:bg-slate-800/60 border border-slate-900/[0.06] dark:border-white/[0.06] px-3 py-2 space-y-1 text-[11px] text-slate-600 dark:text-slate-300">
                    {dataSummaryItems.map((item) => (
                      <li key={item} className="flex items-start gap-1.5">
                        <span className="mt-1.5 w-1 h-1 rounded-full bg-rose-500 shrink-0" />
                        <span className="break-words">{item}</span>
                      </li>
                    ))}
                  </ul>
                )}
              </div>

              <div className="px-5 py-3 bg-slate-50/70 dark:bg-slate-800/40 border-t border-slate-900/[0.06] dark:border-white/[0.06] flex items-center justify-end gap-2">
                <button
                  type="button"
                  autoFocus
                  onClick={() => setConfirmResetOpen(false)}
                  className={`h-8 px-3 rounded-lg text-xs font-semibold border border-slate-900/[0.12] dark:border-white/[0.12] bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer transition-colors duration-150 ${FOCUS_RING}`}
                >
                  Huỷ
                </button>
                <button
                  type="button"
                  onClick={performReset}
                  className={`h-8 px-3 rounded-lg text-xs font-semibold bg-rose-600 hover:bg-rose-700 text-white cursor-pointer transition-colors duration-150 ${FOCUS_RING}`}
                >
                  Đảm bảo, làm sạch
                </button>
              </div>
            </div>
          </div>,
          document.body
        )}
    </section>
  );
}
