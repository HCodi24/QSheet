import { Download, RefreshCw } from "lucide-react";
import type { UpdateUiState } from "../../update";
import { QSheetSpinner } from "../QSheetLoader";
import { FOCUS_RING, MOTION_COLORS, formatBytes } from "./shared";

interface AboutSectionProps {
  isNative: boolean;
  appVersion: string;
  updateState: UpdateUiState;
  onCheckUpdate: () => void;
  onInstallUpdate: () => void;
}

export function AboutSection({
  isNative,
  appVersion,
  updateState,
  onCheckUpdate,
  onInstallUpdate,
}: AboutSectionProps) {
  const isBusy =
    updateState.phase === "checking" ||
    updateState.phase === "downloading" ||
    updateState.phase === "installing";

  return (
    <div>
      <h3 className="text-lg font-semibold tracking-tight text-slate-900 dark:text-slate-100">
        Thông tin
      </h3>
      <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">
        Chi tiết phiên bản và định dạng bản vẽ được QSheet hỗ trợ.
      </p>

      <div className="mt-4 rounded-xl border border-slate-900/[0.08] dark:border-white/[0.08] bg-white dark:bg-slate-900 divide-y divide-slate-900/[0.06] dark:divide-white/[0.06] overflow-hidden">
        <div className="px-4 py-3.5 space-y-3">
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-3 min-w-0">
              <div className="w-8 h-8 rounded-lg border border-slate-900/[0.08] dark:border-white/[0.08] bg-slate-50 dark:bg-slate-800/70 grid place-items-center shrink-0">
                <img
                  src="/qsheet-icon.svg"
                  alt="QSheet"
                  className="w-5 h-5 rounded"
                />
              </div>
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <span className="text-[13px] font-medium text-slate-900 dark:text-slate-100">
                    QSheet
                  </span>
                  <span className="px-1.5 py-0.5 rounded-md text-[11px] font-mono tabular-nums bg-slate-100 dark:bg-slate-800 text-slate-500 dark:text-slate-400">
                    v{appVersion}
                  </span>
                </div>
                <div className="mt-0.5 flex items-center gap-1.5 text-xs text-slate-500 dark:text-slate-400">
                  {isBusy ? (
                    <QSheetSpinner className="w-3.5 h-3.5 text-[#1E3A8A] dark:text-[#60a5fa] shrink-0" />
                  ) : (
                    <span
                      aria-hidden="true"
                      className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                        updateState.phase === "error"
                          ? "bg-amber-500"
                          : updateState.phase === "available"
                            ? "bg-[#1E3A8A] dark:bg-[#3b82f6]"
                            : updateState.phase === "unsupported"
                              ? "bg-slate-400 dark:bg-slate-500"
                              : "bg-emerald-500"
                      }`}
                    />
                  )}
                  <span className="truncate">
                    {updateState.phase === "idle" &&
                      (isNative ? "Desktop (Tauri)" : "Web Preview")}
                    {updateState.phase === "checking" &&
                      "Đang kiểm tra bản cập nhật…"}
                    {updateState.phase === "up-to-date" &&
                      "Bạn đang dùng phiên bản mới nhất"}
                    {updateState.phase === "available" &&
                      `Có bản cập nhật mới v${updateState.version}`}
                    {updateState.phase === "downloading" &&
                      (updateState.progress.total
                        ? `Đang tải v${updateState.version} (${Math.min(
                            100,
                            Math.round(
                              (updateState.progress.downloaded /
                                updateState.progress.total) *
                                100
                            )
                          )}%)`
                        : `Đang tải v${updateState.version} (${formatBytes(
                            updateState.progress.downloaded
                          )})`)}
                    {updateState.phase === "installing" &&
                      "Đang cài đặt và khởi động lại…"}
                    {updateState.phase === "unsupported" && updateState.message}
                    {updateState.phase === "error" &&
                      "Kiểm tra cập nhật không thành công"}
                  </span>
                </div>
              </div>
            </div>

            <div className="flex items-center gap-1.5 shrink-0">
              {updateState.phase === "available" ? (
                <>
                  <button
                    type="button"
                    onClick={onCheckUpdate}
                    aria-label="Kiểm tra lại"
                    title="Kiểm tra lại"
                    className={`w-8 h-8 grid place-items-center rounded-lg border border-slate-900/[0.12] dark:border-white/[0.12] text-slate-600 dark:text-slate-300 hover:bg-slate-50 dark:hover:bg-slate-800 cursor-pointer ${MOTION_COLORS} ${FOCUS_RING}`}
                  >
                    <RefreshCw className="w-3.5 h-3.5" strokeWidth={1.5} />
                  </button>
                  <button
                    type="button"
                    onClick={onInstallUpdate}
                    className={`inline-flex items-center gap-1.5 h-8 px-3 rounded-lg text-xs font-medium bg-[#1E3A8A] text-white hover:bg-[#1e3a8a]/90 dark:bg-[#2563eb] dark:hover:bg-[#1d4ed8] cursor-pointer ${MOTION_COLORS} ${FOCUS_RING}`}
                  >
                    <Download className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
                    <span>Cập nhật v{updateState.version}</span>
                  </button>
                </>
              ) : (
                <button
                  type="button"
                  onClick={onCheckUpdate}
                  disabled={isBusy}
                  className={`inline-flex items-center gap-1.5 h-8 px-3 rounded-lg text-xs font-medium border border-slate-900/[0.12] dark:border-white/[0.12] text-slate-700 dark:text-slate-200 hover:bg-slate-50 dark:hover:bg-slate-800 disabled:opacity-55 cursor-pointer disabled:cursor-default ${MOTION_COLORS} ${FOCUS_RING}`}
                >
                  {isBusy ? (
                    <QSheetSpinner className="w-3.5 h-3.5 shrink-0" />
                  ) : (
                    <RefreshCw className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
                  )}
                  <span>
                    {updateState.phase === "checking"
                      ? "Đang kiểm tra…"
                      : updateState.phase === "downloading"
                        ? "Đang tải…"
                        : updateState.phase === "installing"
                          ? "Đang cài…"
                          : "Kiểm tra cập nhật"}
                  </span>
                </button>
              )}
            </div>
          </div>

          {/* Download progress bar */}
          {updateState.phase === "downloading" && (
            <div className="space-y-1.5">
              <div className="h-1.5 w-full rounded-full bg-slate-100 dark:bg-slate-800 overflow-hidden">
                <div
                  className="h-full rounded-full bg-[#1E3A8A] dark:bg-[#3b82f6] transition-[width] duration-150 ease-out"
                  style={{
                    width: updateState.progress.total
                      ? `${Math.min(
                          100,
                          Math.round(
                            (updateState.progress.downloaded /
                              updateState.progress.total) *
                              100
                          )
                        )}%`
                      : "35%",
                  }}
                />
              </div>
              <div className="flex items-center justify-between text-[11px] font-mono tabular-nums text-slate-500 dark:text-slate-400">
                <span>{formatBytes(updateState.progress.downloaded)}</span>
                {updateState.progress.total && (
                  <span>{formatBytes(updateState.progress.total)}</span>
                )}
              </div>
            </div>
          )}

          {/* Optional release notes */}
          {updateState.phase === "available" && updateState.body && (
            <div className="max-h-28 overflow-y-auto rounded-lg bg-slate-50 dark:bg-slate-800/60 border border-slate-900/[0.06] dark:border-white/[0.06] px-3 py-2 text-xs text-slate-600 dark:text-slate-300 whitespace-pre-wrap leading-relaxed">
              {updateState.body}
            </div>
          )}

          {/* Inline error details */}
          {updateState.phase === "error" && (
            <div className="rounded-lg bg-amber-50/80 dark:bg-amber-950/30 border border-amber-500/20 px-3 py-2 text-xs text-amber-800 dark:text-amber-300 break-words">
              {updateState.message}
            </div>
          )}
        </div>

        <div className="px-4 py-3 flex items-center justify-between gap-3">
          <div>
            <div className="text-[13px] font-medium text-slate-900 dark:text-slate-100">
              Định dạng đầu vào
            </div>
            <div className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
              Bản vẽ kết cấu, kiến trúc và mặt bằng CAD
            </div>
          </div>
          <span className="shrink-0 font-mono text-xs text-slate-600 dark:text-slate-300">
            PDF · DWG
          </span>
        </div>

        <div className="px-4 py-3 flex items-center justify-between gap-3">
          <div>
            <div className="text-[13px] font-medium text-slate-900 dark:text-slate-100">
              Định dạng xuất bảng tính
            </div>
            <div className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
              Thống kê cốt thép dầm và dữ liệu cửa
            </div>
          </div>
          <span className="shrink-0 font-mono text-xs text-slate-600 dark:text-slate-300">
            Excel (.xlsx)
          </span>
        </div>
      </div>
    </div>
  );
}
