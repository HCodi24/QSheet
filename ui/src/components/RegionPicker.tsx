import type { ReactNode } from "react";
import { Pentagon, SquareDashed, X } from "lucide-react";
import type { RegionShape } from "../types";

const FOCUS_RING =
  "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50";

export interface RegionPickerProps {
  label: string;
  shape: RegionShape;
  selecting: boolean;
  hasRegion: boolean;
  disabled?: boolean;
  busy?: boolean;
  onSelectRegion: (shape: RegionShape) => void;
  onCancelRegion: () => void;
  onClearRegion: () => void;
  hint: ReactNode;
}

/** Shared polygon / rectangle region selector used across Paint and Excel panels. */
export function RegionPicker({
  label,
  shape,
  selecting,
  hasRegion,
  disabled = false,
  busy = false,
  onSelectRegion,
  onCancelRegion,
  onClearRegion,
  hint,
}: RegionPickerProps) {
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-center justify-between gap-2">
        <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
          {label}
        </span>
        {hasRegion && !selecting && (
          <button
            type="button"
            disabled={busy}
            onClick={onClearRegion}
            className={`h-6 px-1.5 rounded-md text-[11px] font-medium text-slate-500 dark:text-slate-400 hover:text-rose-600 dark:hover:text-rose-400 hover:bg-rose-50 dark:hover:bg-rose-950/40 cursor-pointer disabled:opacity-45 disabled:cursor-default transition-colors ${FOCUS_RING}`}
          >
            Xoá vùng
          </button>
        )}
      </div>

      <div role="group" aria-label={label} className="grid grid-cols-2 gap-1.5">
        {(
          [
            ["polygon", "Đa giác", Pentagon],
            ["rect", "Chữ nhật", SquareDashed],
          ] as const
        ).map(([value, buttonLabel, Icon]) => {
          const active = selecting && shape === value;
          return (
            <button
              key={value}
              type="button"
              disabled={!active && disabled}
              aria-pressed={active}
              aria-label={
                active
                  ? `Huỷ chọn vùng ${buttonLabel.toLowerCase()}`
                  : `Chọn vùng ${buttonLabel.toLowerCase()}`
              }
              title={
                active
                  ? "Bấm để huỷ chọn vùng"
                  : hasRegion
                    ? `Khoanh lại vùng theo kiểu ${buttonLabel.toLowerCase()}`
                    : `Khoanh vùng theo kiểu ${buttonLabel.toLowerCase()}`
              }
              onClick={() => (active ? onCancelRegion() : onSelectRegion(value))}
              className={`h-9 px-2.5 inline-flex items-center justify-center gap-1.5 rounded-lg text-xs font-semibold cursor-pointer disabled:opacity-45 disabled:cursor-default transition-colors duration-150 ${FOCUS_RING} ${
                active
                  ? "bg-[#1E3A8A] hover:bg-[#172e6e] text-white"
                  : "border border-[#1E3A8A]/25 dark:border-[#60a5fa]/30 bg-[#1E3A8A]/[0.06] dark:bg-[#3b82f6]/12 text-[#1E3A8A] dark:text-[#93c5fd] hover:bg-[#1E3A8A]/[0.12] dark:hover:bg-[#3b82f6]/20"
              }`}
            >
              {active ? (
                <X className="w-3.5 h-3.5 shrink-0" strokeWidth={1.75} />
              ) : (
                <Icon
                  className="w-3.5 h-3.5 shrink-0 text-[#1E3A8A] dark:text-[#60a5fa]"
                  strokeWidth={1.6}
                />
              )}
              <span>{active ? "Huỷ" : buttonLabel}</span>
            </button>
          );
        })}
      </div>

      <p
        className={`text-[11px] leading-relaxed flex items-center gap-1.5 ${
          selecting
            ? "text-slate-600 dark:text-slate-300"
            : "text-slate-400 dark:text-slate-500"
        }`}
      >
        {hint}
      </p>
    </div>
  );
}
