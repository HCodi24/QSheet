import { Check, Moon, Sun } from "lucide-react";
import { FOCUS_RING, MOTION_COLORS } from "./shared";

interface AppearanceSectionProps {
  dark: boolean;
  onChangeDark: (dark: boolean) => void;
}

export function AppearanceSection({
  dark,
  onChangeDark,
}: AppearanceSectionProps) {
  return (
    <div>
      <h3 className="text-lg font-semibold tracking-tight text-slate-900 dark:text-slate-100">
        Giao diện
      </h3>
      <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">
        Chọn chế độ màu nền cho toàn bộ cửa sổ làm việc và khung bản vẽ.
      </p>

      <div className="mt-4 rounded-xl border border-slate-900/[0.08] dark:border-white/[0.08] bg-white dark:bg-slate-900 divide-y divide-slate-900/[0.06] dark:divide-white/[0.06] overflow-hidden">
        {/* Light Mode Row */}
        <div className="px-4 py-3 flex items-center justify-between gap-3">
          <div className="flex items-center gap-3 min-w-0">
            <div className="w-8 h-8 rounded-lg border border-slate-900/[0.08] dark:border-white/[0.08] bg-slate-50 dark:bg-slate-800/70 grid place-items-center text-slate-600 dark:text-slate-300 shrink-0">
              <Sun className="w-4 h-4" strokeWidth={1.5} />
            </div>
            <div className="min-w-0">
              <div className="text-[13px] font-medium text-slate-900 dark:text-slate-100">
                Nền sáng
              </div>
              <div className="mt-0.5 flex items-center gap-1.5 text-xs text-slate-500 dark:text-slate-400">
                <span
                  aria-hidden="true"
                  className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                    !dark
                      ? "bg-emerald-500"
                      : "bg-slate-300 dark:bg-slate-600"
                  }`}
                />
                <span className="truncate">
                  {!dark ? "Đang dùng" : "Bề mặt giấy sáng, dễ đọc ban ngày"}
                </span>
              </div>
            </div>
          </div>
          <button
            type="button"
            onClick={() => onChangeDark(false)}
            disabled={!dark}
            className={`shrink-0 inline-flex items-center gap-1.5 h-8 px-3 rounded-lg text-xs font-medium ${MOTION_COLORS} ${FOCUS_RING} ${
              !dark
                ? "bg-slate-100 dark:bg-slate-800 text-slate-700 dark:text-slate-200 cursor-default"
                : "border border-slate-900/[0.12] dark:border-white/[0.12] text-slate-700 dark:text-slate-200 hover:bg-slate-50 dark:hover:bg-slate-800 cursor-pointer"
            }`}
          >
            {!dark && (
              <Check
                className="w-3.5 h-3.5 text-emerald-600 dark:text-emerald-400"
                strokeWidth={1.75}
              />
            )}
            <span>{!dark ? "Đang chọn" : "Áp dụng"}</span>
          </button>
        </div>

        {/* Dark Mode Row */}
        <div className="px-4 py-3 flex items-center justify-between gap-3">
          <div className="flex items-center gap-3 min-w-0">
            <div className="w-8 h-8 rounded-lg border border-slate-900/[0.08] dark:border-white/[0.08] bg-slate-50 dark:bg-slate-800/70 grid place-items-center text-slate-600 dark:text-slate-300 shrink-0">
              <Moon className="w-4 h-4" strokeWidth={1.5} />
            </div>
            <div className="min-w-0">
              <div className="text-[13px] font-medium text-slate-900 dark:text-slate-100">
                Nền tối
              </div>
              <div className="mt-0.5 flex items-center gap-1.5 text-xs text-slate-500 dark:text-slate-400">
                <span
                  aria-hidden="true"
                  className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                    dark
                      ? "bg-emerald-500"
                      : "bg-slate-300 dark:bg-slate-600"
                  }`}
                />
                <span className="truncate">
                  {dark
                    ? "Đang dùng"
                    : "Giảm chói mắt khi làm việc lâu hoặc ban đêm"}
                </span>
              </div>
            </div>
          </div>
          <button
            type="button"
            onClick={() => onChangeDark(true)}
            disabled={dark}
            className={`shrink-0 inline-flex items-center gap-1.5 h-8 px-3 rounded-lg text-xs font-medium ${MOTION_COLORS} ${FOCUS_RING} ${
              dark
                ? "bg-slate-100 dark:bg-slate-800 text-slate-700 dark:text-slate-200 cursor-default"
                : "border border-slate-900/[0.12] dark:border-white/[0.12] text-slate-700 dark:text-slate-200 hover:bg-slate-50 dark:hover:bg-slate-800 cursor-pointer"
            }`}
          >
            {dark && (
              <Check
                className="w-3.5 h-3.5 text-emerald-600 dark:text-emerald-400"
                strokeWidth={1.75}
              />
            )}
            <span>{dark ? "Đang chọn" : "Áp dụng"}</span>
          </button>
        </div>
      </div>
    </div>
  );
}
