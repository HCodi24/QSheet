import { useState } from "react";
import { ChevronDown, LayoutGrid } from "lucide-react";

interface PaintBeamSectionProps {
  hasDwg: boolean;
}

export function PaintBeamSection({ hasDwg }: PaintBeamSectionProps) {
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
          <LayoutGrid
            className="w-4 h-4 text-[#1E3A8A] dark:text-[#60a5fa] shrink-0"
            strokeWidth={1.5}
          />
          <span className="text-[13px] font-semibold text-slate-900 dark:text-slate-100 truncate">
            Dầm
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
          <p className="text-xs text-slate-500 dark:text-slate-400 leading-relaxed">
            {hasDwg
              ? "Các công cụ tô màu cấu kiện dầm trên bản vẽ sẽ nằm trong mục này."
              : "Mở bản vẽ DWG để tô màu các cấu kiện dầm."}
          </p>
        </div>
      )}
    </section>
  );
}
