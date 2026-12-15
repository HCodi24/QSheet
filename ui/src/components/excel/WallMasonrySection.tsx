import { useEffect, useRef, useState } from "react";
import {
  AlertTriangle,
  BrickWall,
  ChevronDown,
  FileSpreadsheet,
  FolderOpen,
  Loader2,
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

  const hasDoors = (masonry.doorData?.count ?? 0) > 0;
  const prevHasDoorsRef = useRef(hasDoors);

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
            <button
              type="button"
              onClick={masonry.resumeFromExcel}
              disabled={masonry.resuming}
              className={`w-full h-9 px-3 inline-flex items-center justify-center gap-2 rounded-lg text-xs font-semibold border border-slate-900/[0.12] dark:border-white/[0.12] text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-45 cursor-pointer disabled:cursor-default transition-colors duration-150 ${FOCUS_RING}`}
            >
              {masonry.resuming ? (
                <>
                  <Loader2
                    className="w-3.5 h-3.5 shrink-0 animate-spin"
                    strokeWidth={1.5}
                  />
                  <span>Đang đọc file…</span>
                </>
              ) : (
                <>
                  <FolderOpen className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
                  <span>Mở file đang làm dở</span>
                </>
              )}
            </button>

            {masonry.workbookName && (
              <div className="mt-2 flex items-start gap-1.5 text-[11px] text-slate-500 dark:text-slate-400">
                <FileSpreadsheet
                  className="w-3.5 h-3.5 shrink-0 mt-px"
                  strokeWidth={1.5}
                />
                <span className="min-w-0 break-words">
                  {masonry.workbookName}
                  {masonry.resumeStep !== null && masonry.resumeStep > 1 && (
                    <span className="text-slate-400 dark:text-slate-500">
                      {` · đã xong Bước ${masonry.resumeStep - 1} → tiếp Bước ${masonry.resumeStep}`}
                    </span>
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
              ready={hasDoors}
              expanded={step2Open}
              onToggle={() => setStep2Open((v) => !v)}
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
              ready={hasDoors}
              expanded={step3Open}
              onToggle={() => setStep3Open((v) => !v)}
            />
          </div>
        </div>
      )}
    </section>
  );
}
