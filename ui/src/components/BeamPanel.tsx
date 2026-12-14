import { useMemo, useState } from "react";
import {
  AlertTriangle,
  Check,
  CheckCircle2,
  Copy,
  FileSpreadsheet,
  MapPin,
  Pentagon,
  ScanLine,
  Search,
  Table2,
  Trash2,
} from "lucide-react";
import type { BeamCode, ColumnMeta, ExportBeamResult, Spot } from "../types";
import { QSheetSpinner } from "./QSheetLoader";

interface BeamPanelProps {
  hasPdf: boolean;
  pageCount: number;
  currentPage: number;
  codes: BeamCode[];
  inRegion: boolean;
  scanning: boolean;
  regionActive: boolean;
  scheduleRange: [number, number];
  columns: ColumnMeta[];
  ticked: boolean[];
  schedulePages: number[] | null;
  checkingCols: boolean;
  exporting: boolean;
  exportResult: ExportBeamResult | null;
  error: string | null;
  onScanPage: () => void;
  onStartRegionScan: () => void;
  onClearRegion: () => void;
  onSelectSpot: (spot: Spot, label: string) => void;
  onChangeScheduleRange: (range: [number, number]) => void;
  onCheckColumns: () => void;
  onToggleColumn: (index: number) => void;
  onExportExcel: () => void;
}

export function BeamPanel({
  hasPdf,
  pageCount,
  currentPage,
  codes,
  inRegion,
  scanning,
  regionActive,
  scheduleRange,
  columns,
  ticked,
  schedulePages,
  checkingCols,
  exporting,
  exportResult,
  error,
  onScanPage,
  onStartRegionScan,
  onClearRegion,
  onSelectSpot,
  onChangeScheduleRange,
  onCheckColumns,
  onToggleColumn,
  onExportExcel,
}: BeamPanelProps) {
  const [filter, setFilter] = useState("");
  const [copied, setCopied] = useState(false);

  const filtered = useMemo(() => {
    const q = filter.trim().toLowerCase();
    if (!q) return codes;
    return codes.filter((c) => c.name.toLowerCase().includes(q));
  }, [codes, filter]);

  function handleCopy() {
    if (!codes.length) return;
    navigator.clipboard.writeText(codes.map((c) => c.name).join("\n"));
    setCopied(true);
    setTimeout(() => setCopied(false), 1600);
  }

  return (
    <div className="flex flex-col gap-4 p-4">
      {/* Step 1: Scan codes */}
      <section className="rounded-xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900/60 p-3.5">
        <div className="flex items-center justify-between mb-2.5">
          <h2 className="text-xs font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
            1. Quét mã cấu kiện
          </h2>
          {hasPdf && (
            <span className="text-[11px] font-mono tabular-nums text-slate-400">
              Trang {currentPage + 1}
            </span>
          )}
        </div>

        <div className="grid grid-cols-2 gap-2">
          <button
            type="button"
            disabled={!hasPdf || scanning}
            onClick={onScanPage}
            className="inline-flex items-center justify-center gap-1.5 h-9 px-3 rounded-lg text-xs font-semibold bg-[#1E3A8A] hover:bg-[#172e6e] disabled:opacity-40 text-white transition cursor-pointer disabled:cursor-default"
          >
            {scanning ? <QSheetSpinner className="w-3.5 h-3.5" /> : <ScanLine className="w-3.5 h-3.5" />}
            Quét trang này
          </button>
          <button
            type="button"
            disabled={!hasPdf || scanning}
            onClick={onStartRegionScan}
            className="inline-flex items-center justify-center gap-1.5 h-9 px-3 rounded-lg text-xs font-semibold bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 disabled:opacity-40 text-slate-800 dark:text-slate-100 transition cursor-pointer disabled:cursor-default"
          >
            <Pentagon className="w-3.5 h-3.5 text-emerald-600 dark:text-emerald-400" />
            Quét theo vùng
          </button>
        </div>

        {regionActive && (
          <button
            type="button"
            onClick={onClearRegion}
            className="mt-2 w-full inline-flex items-center justify-center gap-1.5 h-7 rounded-md text-[11px] font-medium text-rose-600 dark:text-rose-400 hover:bg-rose-50 dark:hover:bg-rose-950/40 transition cursor-pointer"
          >
            <Trash2 className="w-3 h-3" />
            Xoá vùng khoanh hiện tại
          </button>
        )}

        {/* Scanned codes list */}
        {codes.length > 0 && (
          <div className="mt-3 pt-3 border-t border-slate-100 dark:border-slate-800">
            <div className="flex items-center justify-between gap-2 mb-2">
              <span className="text-xs font-semibold text-slate-700 dark:text-slate-200">
                Tìm thấy{" "}
                <span className="font-mono text-emerald-600 dark:text-emerald-400">
                  {codes.length}
                </span>{" "}
                mã{inRegion ? " (trong vùng)" : ""}
              </span>
              <button
                type="button"
                onClick={handleCopy}
                className="inline-flex items-center gap-1 px-2 py-1 rounded-md text-[11px] font-medium text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800 transition cursor-pointer"
              >
                {copied ? <Check className="w-3 h-3 text-emerald-500" /> : <Copy className="w-3 h-3" />}
                {copied ? "Đã chép" : "Sao chép"}
              </button>
            </div>

            <div className="relative mb-2">
              <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
              <input
                type="text"
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
                placeholder="Lọc mã (VD: D3.40)…"
                className="w-full h-7 pl-8 pr-2.5 rounded-md text-xs bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 text-slate-800 dark:text-slate-100 placeholder:text-slate-400 focus:outline-none focus:ring-2 focus:ring-emerald-500/35"
              />
            </div>

            <div className="max-h-40 overflow-y-auto flex flex-wrap gap-1.5 pr-1">
              {filtered.map((code) => (
                <button
                  key={code.name}
                  type="button"
                  onClick={() => {
                    if (code.spots[0]) onSelectSpot(code.spots[0], code.name);
                  }}
                  className="inline-flex items-center gap-1 px-2 py-1 rounded-md text-[11px] font-mono font-semibold bg-slate-100 hover:bg-[#1E3A8A] hover:text-white dark:bg-slate-800 dark:hover:bg-emerald-600 text-slate-700 dark:text-slate-200 transition cursor-pointer"
                  title="Bấm để định vị trên bản vẽ"
                >
                  <MapPin className="w-2.5 h-2.5 opacity-60" />
                  {code.name}
                </button>
              ))}
            </div>
          </div>
        )}
      </section>

      {/* Step 2: Schedule Range & Columns */}
      <section className="rounded-xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900/60 p-3.5">
        <div className="flex items-center justify-between mb-2.5">
          <h2 className="text-xs font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
            2. Bảng thống kê &amp; Cột xuất
          </h2>
          {schedulePages && (
            <span className="text-[11px] font-semibold text-emerald-600 dark:text-emerald-400">
              {schedulePages.length} trang bảng
            </span>
          )}
        </div>

        <div className="flex items-center gap-2 mb-2.5">
          <label className="text-xs text-slate-500 dark:text-slate-400 shrink-0">Từ trang</label>
          <input
            type="number"
            min={1}
            max={Math.max(1, pageCount)}
            value={scheduleRange[0]}
            onChange={(e) => {
              const v = Math.max(1, Math.min(Math.max(1, pageCount), Number(e.target.value) || 1));
              onChangeScheduleRange([v, Math.max(v, scheduleRange[1])]);
            }}
            className="w-16 h-8 px-2 text-center font-mono tabular-nums text-xs rounded-lg bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-700"
          />
          <label className="text-xs text-slate-500 dark:text-slate-400 shrink-0">đến</label>
          <input
            type="number"
            min={1}
            max={Math.max(1, pageCount)}
            value={scheduleRange[1]}
            onChange={(e) => {
              const v = Math.max(1, Math.min(Math.max(1, pageCount), Number(e.target.value) || 1));
              onChangeScheduleRange([Math.min(v, scheduleRange[0]), v]);
            }}
            className="w-16 h-8 px-2 text-center font-mono tabular-nums text-xs rounded-lg bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-700"
          />
          <button
            type="button"
            disabled={!hasPdf || checkingCols}
            onClick={onCheckColumns}
            className="ml-auto inline-flex items-center gap-1 h-8 px-2.5 rounded-lg text-xs font-semibold bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 disabled:opacity-40 text-slate-700 dark:text-slate-200 transition cursor-pointer"
          >
            {checkingCols ? <QSheetSpinner className="w-3.5 h-3.5" /> : <Table2 className="w-3.5 h-3.5" />}
            Kiểm tra
          </button>
        </div>

        <div className="space-y-1 max-h-48 overflow-y-auto pr-1">
          {columns.map((col) => (
            <label
              key={col.index}
              className={`flex items-center gap-2 px-2 py-1 rounded-md text-xs cursor-pointer transition ${
                col.available
                  ? "hover:bg-slate-50 dark:hover:bg-slate-800/70 text-slate-700 dark:text-slate-200"
                  : "opacity-45 text-slate-400"
              }`}
            >
              <input
                type="checkbox"
                checked={!!ticked[col.index]}
                disabled={!col.available}
                onChange={() => onToggleColumn(col.index)}
                className="rounded border-slate-300 text-emerald-600 focus:ring-emerald-500"
              />
              <span className="truncate">{col.name}</span>
            </label>
          ))}
        </div>

        <button
          type="button"
          disabled={!hasPdf || codes.length === 0 || exporting}
          onClick={onExportExcel}
          className="mt-3.5 w-full inline-flex items-center justify-center gap-2 h-10 px-4 rounded-xl text-xs font-bold bg-emerald-600 hover:bg-emerald-700 active:scale-[0.99] disabled:opacity-40 text-white transition cursor-pointer disabled:cursor-default shadow-xs"
        >
          {exporting ? <QSheetSpinner className="w-4 h-4" /> : <FileSpreadsheet className="w-4 h-4" />}
          {exporting ? "Đang xuất Excel…" : "Xuất Excel thống kê thép…"}
        </button>
      </section>

      {/* Feedback banners */}
      {error && (
        <div className="flex items-start gap-2 p-3 rounded-xl bg-rose-50 dark:bg-rose-950/40 border border-rose-200 dark:border-rose-900 text-xs text-rose-700 dark:text-rose-300">
          <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5" />
          <span>{error}</span>
        </div>
      )}

      {exportResult && (
        <div className="p-3.5 rounded-xl bg-emerald-50 dark:bg-emerald-950/40 border border-emerald-200 dark:border-emerald-800/70 text-xs text-emerald-900 dark:text-emerald-200 space-y-1.5">
          <div className="flex items-center gap-1.5 font-bold">
            <CheckCircle2 className="w-4 h-4 text-emerald-600 dark:text-emerald-400" />
            Đã xuất {exportResult.rows} dòng thép thành công
          </div>
          <div className="font-mono text-[11px] opacity-80 break-all">{exportResult.output}</div>
          {exportResult.suspect > 0 && (
            <div className="text-amber-700 dark:text-amber-300">
              • {exportResult.suspect} dòng số liệu cần rà soát lại (đã tô màu trong Excel)
            </div>
          )}
          {exportResult.missing.length > 0 && (
            <div className="text-amber-700 dark:text-amber-300">
              • Chưa thấy trong bảng: {exportResult.missing.join(", ")}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
