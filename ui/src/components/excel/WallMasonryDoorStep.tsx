import {
  AlertTriangle,
  ArrowRight,
  Check,
  CheckCircle2,
  ChevronDown,
  DoorOpen,
  FileSpreadsheet,
  FileText,
  FolderOpen,
  Trash2,
} from "lucide-react";
import type { WallMasonryExcel } from "../../hooks/useWallMasonryExcel";
import type { PdfInfo } from "../../types";
import { PageRangeInput } from "../PageRangeInput";
import { QSheetSpinner } from "../QSheetLoader";

interface WallMasonryDoorStepProps {
  openPdfs: PdfInfo[];
  masonry: WallMasonryExcel;
  expanded: boolean;
  onToggle: () => void;
  onContinue?: () => void;
}

const FOCUS_RING =
  "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50";

export function WallMasonryDoorStep({
  openPdfs,
  masonry,
  expanded,
  onToggle,
  onContinue,
}: WallMasonryDoorStepProps) {
  const {
    doorPdf,
    doorRange,
    loadingDoors,
    exportingDoors,
    doorData,
    doorExportOutput,
    doorError,
  } = masonry;

  const busy = loadingDoors || exportingDoors;
  const pageCount = Math.max(1, doorPdf?.pageCount ?? 1);
  const hasDoors = (doorData?.count ?? 0) > 0;

  return (
    <div className="space-y-2.5">
      {/* Step header */}
      <div className="flex items-center justify-between gap-2">
        <button
          type="button"
          onClick={onToggle}
          aria-expanded={expanded}
          className={`flex-1 flex items-center gap-2 min-w-0 text-left rounded-md py-0.5 cursor-pointer ${FOCUS_RING}`}
        >
          <span
            className={`w-5 h-5 rounded-full grid place-items-center text-[11px] font-mono font-semibold shrink-0 ${
              hasDoors
                ? "bg-emerald-600 text-white"
                : "bg-[#1E3A8A]/10 text-[#1E3A8A] dark:bg-[#3b82f6]/15 dark:text-[#60a5fa]"
            }`}
          >
            {hasDoors ? <Check className="w-3 h-3" strokeWidth={2.5} /> : "1"}
          </span>
          <span className="text-xs font-semibold text-slate-900 dark:text-slate-100 truncate">
            Data cửa (PDF)
          </span>
        </button>

        <div className="flex items-center gap-1 shrink-0">
          {doorData && (
            <>
              <span className="px-1.5 py-0.5 rounded-md text-[11px] font-mono tabular-nums font-semibold bg-emerald-50 text-emerald-700 dark:bg-emerald-950/50 dark:text-emerald-300">
                {doorData.count} cửa
              </span>
              <button
                type="button"
                onClick={masonry.clearDoors}
                title="Xoá dữ liệu cửa đã lấy"
                aria-label="Xoá dữ liệu cửa đã lấy"
                className={`w-6 h-6 grid place-items-center rounded-md text-slate-400 hover:text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-950/40 dark:hover:text-rose-400 cursor-pointer transition-colors duration-150 ${FOCUS_RING}`}
              >
                <Trash2 className="w-3.5 h-3.5" strokeWidth={1.5} />
              </button>
            </>
          )}
          <button
            type="button"
            onClick={onToggle}
            aria-label={expanded ? "Thu gọn bước 1" : "Mở rộng bước 1"}
            className={`w-6 h-6 grid place-items-center rounded-md text-slate-400 hover:text-slate-600 dark:hover:text-slate-300 cursor-pointer ${FOCUS_RING}`}
          >
            <ChevronDown
              className={`w-3.5 h-3.5 transition-transform duration-150 ${
                expanded ? "rotate-0" : "-rotate-90"
              }`}
              strokeWidth={1.5}
            />
          </button>
        </div>
      </div>

      {expanded && (
        <div className="space-y-2.5">
          {/* PDF source selector */}
      {!doorPdf ? (
        <button
          type="button"
          onClick={masonry.pickDoorPdf}
          className={`w-full h-9 px-3 inline-flex items-center justify-center gap-2 rounded-lg text-xs font-semibold border border-dashed border-slate-300 dark:border-slate-700 bg-slate-50/70 dark:bg-slate-800/40 text-slate-700 dark:text-slate-200 hover:border-[#1E3A8A]/50 hover:text-[#1E3A8A] dark:hover:border-[#3b82f6]/50 dark:hover:text-[#60a5fa] cursor-pointer transition-colors duration-150 ${FOCUS_RING}`}
        >
          <FileText className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
          <span>Chọn file PDF chi tiết cửa…</span>
        </button>
      ) : (
        <div className="space-y-2.5">
          <div className="flex items-center gap-1.5">
            {openPdfs.length > 1 &&
            openPdfs.some((p) => p.path === doorPdf.path) ? (
              <select
                aria-label="Chọn file PDF nguồn data cửa"
                value={doorPdf.path}
                onChange={(e) => {
                  const found = openPdfs.find((p) => p.path === e.target.value);
                  if (found) masonry.selectOpenPdf(found);
                }}
                className={`flex-1 min-w-0 h-8 px-2 rounded-lg text-xs bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-700 text-slate-800 dark:text-slate-100 ${FOCUS_RING}`}
              >
                {openPdfs.map((pdf) => (
                  <option key={pdf.path} value={pdf.path}>
                    {pdf.name} ({pdf.pageCount} tr.)
                  </option>
                ))}
              </select>
            ) : (
              <div
                title={doorPdf.path}
                className="flex-1 min-w-0 h-8 px-2.5 rounded-lg bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 flex items-center gap-1.5 text-xs"
              >
                <FileText
                  className="w-3.5 h-3.5 text-[#1E3A8A] dark:text-[#60a5fa] shrink-0"
                  strokeWidth={1.5}
                />
                <span className="truncate font-medium text-slate-700 dark:text-slate-200">
                  {doorPdf.name}
                </span>
                <span className="ml-auto font-mono tabular-nums text-[11px] text-slate-400 shrink-0">
                  {doorPdf.pageCount} tr.
                </span>
              </div>
            )}

            <button
              type="button"
              onClick={masonry.pickDoorPdf}
              disabled={busy}
              title="Chọn file PDF khác"
              aria-label="Chọn file PDF khác"
              className={`h-8 px-2 inline-flex items-center gap-1 rounded-lg text-[11px] font-medium border border-slate-900/[0.12] dark:border-white/[0.12] text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-45 cursor-pointer disabled:cursor-default shrink-0 transition-colors duration-150 ${FOCUS_RING}`}
            >
              <FolderOpen className="w-3.5 h-3.5" strokeWidth={1.5} />
              <span>Đổi</span>
            </button>
          </div>

          {/* Page range */}
          <PageRangeInput
            range={doorRange}
            pageCount={pageCount}
            onChange={masonry.setDoorRange}
          />

          {/* Actions: Load door data + optional direct Excel export */}
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              disabled={busy}
              onClick={masonry.loadDoors}
              className={`flex-1 inline-flex items-center justify-center gap-1.5 h-8 px-3 rounded-lg text-xs font-semibold bg-[#1E3A8A] hover:bg-[#172e6e] dark:bg-[#2563eb] dark:hover:bg-[#1d4ed8] disabled:opacity-45 text-white cursor-pointer disabled:cursor-default transition-colors duration-150 ${FOCUS_RING}`}
            >
              {loadingDoors ? (
                <QSheetSpinner className="w-3.5 h-3.5" />
              ) : (
                <DoorOpen className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
              )}
              <span>
                {loadingDoors
                  ? "Đang đọc thẻ cửa…"
                  : doorData
                    ? "Đọc lại data cửa"
                    : "Lấy data cửa"}
              </span>
            </button>

            <button
              type="button"
              disabled={busy}
              onClick={masonry.exportDoors}
              title="Xuất riêng bảng data cửa ra Excel (.xlsx)"
              aria-label="Xuất riêng bảng data cửa ra Excel"
              className={`h-8 px-2.5 inline-flex items-center gap-1 rounded-lg text-xs font-medium border border-slate-900/[0.12] dark:border-white/[0.12] text-emerald-700 dark:text-emerald-400 hover:bg-emerald-50 dark:hover:bg-emerald-950/40 disabled:opacity-45 cursor-pointer disabled:cursor-default shrink-0 transition-colors duration-150 ${FOCUS_RING}`}
            >
              {exportingDoors ? (
                <QSheetSpinner className="w-3.5 h-3.5" />
              ) : (
                <FileSpreadsheet
                  className="w-3.5 h-3.5 shrink-0"
                  strokeWidth={1.5}
                />
              )}
              <span>.xlsx</span>
            </button>
          </div>
        </div>
      )}

      {/* Parsed doors preview */}
      {doorData && (
        <div className="space-y-2 pt-1">
          {doorData.doors.length > 0 ? (
            <div className="max-h-40 overflow-y-auto rounded-lg border border-slate-200 dark:border-slate-800">
              <table className="w-full text-[11px] font-mono tabular-nums">
                <thead className="sticky top-0 bg-slate-50 dark:bg-slate-800/90 text-slate-500 dark:text-slate-400">
                  <tr>
                    <th className="text-left px-2 py-1 font-semibold">KH</th>
                    <th className="text-right px-2 py-1 font-semibold">
                      R × C (mm)
                    </th>
                    <th className="text-right px-2 py-1 font-semibold">m²</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100 dark:divide-slate-800">
                  {doorData.doors.map((d) => (
                    <tr key={d.code}>
                      <td className="px-2 py-1 font-semibold text-slate-800 dark:text-slate-200">
                        {d.code}
                      </td>
                      <td className="px-2 py-1 text-right text-slate-600 dark:text-slate-300">
                        {d.width} × {d.height}
                      </td>
                      <td className="px-2 py-1 text-right text-emerald-600 dark:text-emerald-400">
                        {((d.width * d.height) / 1_000_000).toFixed(2)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ) : (
            <p className="text-xs text-slate-500 dark:text-slate-400">
              Không tìm thấy thẻ cửa nào trong khoảng trang đã chọn.
            </p>
          )}

          {doorData.skipped.length > 0 && (
            <p className="text-[11px] text-amber-600 dark:text-amber-400">
              Bỏ qua {doorData.skipped.length} thẻ thiếu R/C:{" "}
              {doorData.skipped.join(", ")}
            </p>
          )}

          {doorExportOutput && (
            <div className="flex items-start gap-1.5 text-[11px] text-emerald-700 dark:text-emerald-400">
              <CheckCircle2 className="w-3.5 h-3.5 shrink-0 mt-0.5" />
              <span className="font-mono break-all">{doorExportOutput}</span>
            </div>
          )}
        </div>
      )}

      {/* Error banner */}
      {doorError && (
        <div className="flex items-start gap-2 p-2.5 rounded-lg bg-rose-50 dark:bg-rose-950/40 border border-rose-200 dark:border-rose-900 text-xs text-rose-700 dark:text-rose-300">
          <AlertTriangle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
          <span className="break-words">{doorError}</span>
        </div>
      )}

      {hasDoors && onContinue && (
        <button
          type="button"
          onClick={onContinue}
          className={`w-full h-8 px-3 inline-flex items-center justify-center gap-1.5 rounded-lg text-xs font-semibold bg-emerald-600 hover:bg-emerald-700 text-white cursor-pointer transition-colors duration-150 ${FOCUS_RING}`}
        >
          <span>Tiếp tục Bước 2</span>
          <ArrowRight className="w-3.5 h-3.5 shrink-0" strokeWidth={1.75} />
        </button>
      )}
        </div>
      )}
    </div>
  );
}
