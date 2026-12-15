import { useState } from "react";
import { ChevronDown, Ruler } from "lucide-react";

import type { RegionShape } from "../../types";
import type { Paint } from "../../hooks/usePaint";
import { RegionPicker } from "../RegionPicker";
import { PaintWallSteps } from "./PaintWallSteps";

export interface PaintRegionProps {
  shape: RegionShape;
  selecting: boolean;
  hasRegion: boolean;
  onSelectRegion: (shape: RegionShape) => void;
  onCancelRegion: () => void;
  onClearRegion: () => void;
}

interface PaintWallSectionProps extends PaintRegionProps {
  hasDwg: boolean;
  paint: Paint;
}

export function PaintWallSection({
  hasDwg,
  paint,
  shape,
  selecting,
  hasRegion,
  onSelectRegion,
  onCancelRegion,
  onClearRegion,
}: PaintWallSectionProps) {
  const [open, setOpen] = useState(true);

  return (
    <section className="rounded-xl border border-slate-900/[0.08] dark:border-white/[0.08] bg-white dark:bg-slate-900/60 overflow-hidden">
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        aria-expanded={open}
        className="w-full h-10 px-3.5 flex items-center justify-between gap-2 text-left hover:bg-slate-50 dark:hover:bg-slate-800/50 transition-colors duration-150 cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50"
      >
        <span className="flex items-center gap-2 min-w-0">
          <Ruler
            className="w-4 h-4 text-[#1E3A8A] dark:text-[#60a5fa] shrink-0"
            strokeWidth={1.5}
          />
          <span className="text-[13px] font-semibold text-slate-900 dark:text-slate-100 truncate">
            Tường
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
        <div className="px-3.5 py-3 border-t border-slate-900/[0.06] dark:border-white/[0.06]">
          {!hasDwg ? (
            <p className="text-xs text-slate-500 dark:text-slate-400 leading-relaxed">
              Mở bản vẽ DWG để tô màu các đoạn tường.
            </p>
          ) : (
            <div className="flex flex-col gap-2">
              <RegionPicker
                label="Vùng tô"
                shape={shape}
                selecting={selecting}
                hasRegion={hasRegion}
                disabled={paint.busy}
                busy={paint.busy}
                onSelectRegion={onSelectRegion}
                onCancelRegion={onCancelRegion}
                onClearRegion={onClearRegion}
                hint={
                  selecting
                    ? shape === "rect"
                      ? "Bấm hai góc đối diện của khu vực cần tô."
                      : "Bấm từng điểm quanh khu vực cần tô, bấm lại điểm đầu để đóng vùng."
                    : hasRegion
                      ? "Đã chọn vùng."
                      : "Khoanh khu vực có tường cần tô trên bản vẽ."
                }
              />
              <PaintWallSteps paint={paint} hasRegion={hasRegion} />
            </div>
          )}
        </div>
      )}
    </section>
  );
}
