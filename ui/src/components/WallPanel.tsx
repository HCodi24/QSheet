import {
  AlertTriangle,
  CheckCircle2,
  DoorOpen,
  FileSpreadsheet,
  Pentagon,
  Ruler,
} from "lucide-react";
import type { ExportDoorsResult, WallMeasureResult } from "../types";
import { QSheetSpinner } from "./QSheetLoader";

interface WallPanelProps {
  hasPdf: boolean;
  pageCount: number;
  currentPage: number;
  doorRange: [number, number];
  exportingDoors: boolean;
  doorResult: ExportDoorsResult | null;
  measuringWalls: boolean;
  wallResult: WallMeasureResult | null;
  error: string | null;
  onChangeDoorRange: (range: [number, number]) => void;
  onExportDoors: () => void;
  onMeasureWholePage: () => void;
  onStartRegionMeasure: () => void;
}

export function WallPanel({
  hasPdf,
  pageCount,
  currentPage,
  doorRange,
  exportingDoors,
  doorResult,
  measuringWalls,
  wallResult,
  error,
  onChangeDoorRange,
  onExportDoors,
  onMeasureWholePage,
  onStartRegionMeasure,
}: WallPanelProps) {
  const totalBrick = wallResult?.brick.reduce((s, e) => s + e.metres, 0) ?? 0;
  const totalBlock = wallResult?.block.reduce((s, e) => s + e.metres, 0) ?? 0;

  return (
    <div className="flex flex-col gap-4 p-4">
      {/* Section 1: Doors Data */}
      <section className="rounded-xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900/60 p-3.5">
        <div className="flex items-center gap-1.5 mb-2.5">
          <DoorOpen className="w-4 h-4 text-[#1E3A8A] dark:text-emerald-400" />
          <h2 className="text-xs font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
            1. Xuất Data Cửa (Chi tiết cửa)
          </h2>
        </div>

        <div className="flex items-center gap-2 mb-3">
          <label className="text-xs text-slate-500 dark:text-slate-400">Từ trang</label>
          <input
            type="number"
            min={1}
            max={Math.max(1, pageCount)}
            value={doorRange[0]}
            onChange={(e) => {
              const v = Math.max(1, Math.min(Math.max(1, pageCount), Number(e.target.value) || 1));
              onChangeDoorRange([v, Math.max(v, doorRange[1])]);
            }}
            className="w-16 h-8 px-2 text-center font-mono tabular-nums text-xs rounded-lg bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-700"
          />
          <label className="text-xs text-slate-500 dark:text-slate-400">đến</label>
          <input
            type="number"
            min={1}
            max={Math.max(1, pageCount)}
            value={doorRange[1]}
            onChange={(e) => {
              const v = Math.max(1, Math.min(Math.max(1, pageCount), Number(e.target.value) || 1));
              onChangeDoorRange([Math.min(v, doorRange[0]), v]);
            }}
            className="w-16 h-8 px-2 text-center font-mono tabular-nums text-xs rounded-lg bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-700"
          />
        </div>

        <button
          type="button"
          disabled={!hasPdf || exportingDoors}
          onClick={onExportDoors}
          className="w-full inline-flex items-center justify-center gap-2 h-9 px-4 rounded-xl text-xs font-bold bg-emerald-600 hover:bg-emerald-700 disabled:opacity-40 text-white transition cursor-pointer disabled:cursor-default"
        >
          {exportingDoors ? <QSheetSpinner className="w-3.5 h-3.5" /> : <FileSpreadsheet className="w-3.5 h-3.5" />}
          {exportingDoors ? "Đang đọc thẻ cửa…" : "Xuất Excel data cửa…"}
        </button>

        {doorResult && (
          <div className="mt-3 pt-3 border-t border-slate-100 dark:border-slate-800 space-y-2">
            <div className="flex items-center gap-1.5 text-xs font-semibold text-emerald-700 dark:text-emerald-400">
              <CheckCircle2 className="w-3.5 h-3.5" />
              Đã lưu {doorResult.count} cửa vào Excel
            </div>
            <div className="max-h-36 overflow-y-auto rounded-lg border border-slate-200 dark:border-slate-800">
              <table className="w-full text-[11px] font-mono tabular-nums">
                <thead className="bg-slate-50 dark:bg-slate-800/80 text-slate-500">
                  <tr>
                    <th className="text-left px-2 py-1 font-semibold">KH</th>
                    <th className="text-right px-2 py-1 font-semibold">R × C (mm)</th>
                    <th className="text-right px-2 py-1 font-semibold">m²</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100 dark:divide-slate-800">
                  {doorResult.doors.map((d) => (
                    <tr key={d.code}>
                      <td className="px-2 py-1 font-semibold text-slate-800 dark:text-slate-200">{d.code}</td>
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
            {doorResult.skipped.length > 0 && (
              <p className="text-[11px] text-amber-600 dark:text-amber-400">
                Bỏ qua {doorResult.skipped.length} thẻ thiếu R/C: {doorResult.skipped.join(", ")}
              </p>
            )}
          </div>
        )}
      </section>

      {/* Section 2: Wall Hatch Measurement */}
      <section className="rounded-xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900/60 p-3.5">
        <div className="flex items-center justify-between mb-2.5">
          <div className="flex items-center gap-1.5">
            <Ruler className="w-4 h-4 text-[#1E3A8A] dark:text-emerald-400" />
            <h2 className="text-xs font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
              2. Đo tường theo Hatch (1:100)
            </h2>
          </div>
          {hasPdf && (
            <span className="text-[11px] font-mono tabular-nums text-slate-400">
              Trang {currentPage + 1}
            </span>
          )}
        </div>

        <div className="grid grid-cols-2 gap-2">
          <button
            type="button"
            disabled={!hasPdf || measuringWalls}
            onClick={onMeasureWholePage}
            className="inline-flex items-center justify-center gap-1.5 h-9 px-3 rounded-lg text-xs font-semibold bg-[#1E3A8A] hover:bg-[#172e6e] disabled:opacity-40 text-white transition cursor-pointer disabled:cursor-default"
          >
            {measuringWalls ? <QSheetSpinner className="w-3.5 h-3.5" /> : <Ruler className="w-3.5 h-3.5" />}
            Đo toàn trang
          </button>
          <button
            type="button"
            disabled={!hasPdf || measuringWalls}
            onClick={onStartRegionMeasure}
            className="inline-flex items-center justify-center gap-1.5 h-9 px-3 rounded-lg text-xs font-semibold bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 disabled:opacity-40 text-slate-800 dark:text-slate-100 transition cursor-pointer disabled:cursor-default"
          >
            <Pentagon className="w-3.5 h-3.5 text-emerald-600 dark:text-emerald-400" />
            Đo trong vùng
          </button>
        </div>

        {wallResult && (
          <div className="mt-3 pt-3 border-t border-slate-100 dark:border-slate-800 space-y-3">
            {wallResult.notes.length > 0 && (
              <div className="space-y-1">
                <div className="text-[11px] font-semibold text-slate-500">Ghi chú nhận diện:</div>
                <div className="flex flex-wrap gap-1">
                  {wallResult.notes.map((n) => (
                    <span
                      key={n}
                      className="px-2 py-0.5 rounded bg-slate-100 dark:bg-slate-800 text-[10px] font-medium text-slate-600 dark:text-slate-300"
                    >
                      {n}
                    </span>
                  ))}
                </div>
              </div>
            )}

            <div className="rounded-lg border border-slate-200 dark:border-slate-800 overflow-hidden">
              <table className="w-full text-xs">
                <thead className="bg-slate-50 dark:bg-slate-800/80 text-[11px] text-slate-500">
                  <tr>
                    <th className="text-left px-2.5 py-1.5 font-semibold">Loại tường</th>
                    <th className="text-right px-2.5 py-1.5 font-semibold">Dày (mm)</th>
                    <th className="text-right px-2.5 py-1.5 font-semibold">Dài (m)</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100 dark:divide-slate-800 font-mono tabular-nums">
                  {wallResult.brick.map((e) => (
                    <tr key={`brick-${e.thickness}`}>
                      <td className="px-2.5 py-1.5 font-sans font-medium text-slate-700 dark:text-slate-200">
                        Gạch ống
                      </td>
                      <td className="px-2.5 py-1.5 text-right text-slate-500">{e.thickness}</td>
                      <td className="px-2.5 py-1.5 text-right font-semibold text-slate-900 dark:text-slate-50">
                        {e.metres.toFixed(2)}
                      </td>
                    </tr>
                  ))}
                  {wallResult.block.map((e) => (
                    <tr key={`block-${e.thickness}`}>
                      <td className="px-2.5 py-1.5 font-sans font-medium text-slate-700 dark:text-slate-200">
                        Gạch block
                      </td>
                      <td className="px-2.5 py-1.5 text-right text-slate-500">{e.thickness}</td>
                      <td className="px-2.5 py-1.5 text-right font-semibold text-slate-900 dark:text-slate-50">
                        {e.metres.toFixed(2)}
                      </td>
                    </tr>
                  ))}
                  {wallResult.brick.length === 0 && wallResult.block.length === 0 && (
                    <tr>
                      <td colSpan={3} className="px-2.5 py-3 text-center font-sans text-slate-400">
                        Không thấy nét hatch tường 100/200/300mm ở khu vực này
                      </td>
                    </tr>
                  )}
                </tbody>
                {(totalBrick > 0 || totalBlock > 0) && (
                  <tfoot className="bg-emerald-50/70 dark:bg-emerald-950/30 font-mono tabular-nums text-xs font-bold">
                    <tr>
                      <td colSpan={2} className="px-2.5 py-1.5 font-sans text-emerald-800 dark:text-emerald-300">
                        Tổng chiều dài tường
                      </td>
                      <td className="px-2.5 py-1.5 text-right text-emerald-700 dark:text-emerald-400">
                        {(totalBrick + totalBlock).toFixed(2)} m
                      </td>
                    </tr>
                  </tfoot>
                )}
              </table>
            </div>
          </div>
        )}
      </section>

      {error && (
        <div className="flex items-start gap-2 p-3 rounded-xl bg-rose-50 dark:bg-rose-950/40 border border-rose-200 dark:border-rose-900 text-xs text-rose-700 dark:text-rose-300">
          <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5" />
          <span>{error}</span>
        </div>
      )}
    </div>
  );
}
