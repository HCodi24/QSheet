import {
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  FileSpreadsheet,
  FileText,
  Info,
  Loader2,
  Lock,
  PenTool,
  Pipette,
  Plus,
  RefreshCw,
  ScanLine,
  X,
} from "lucide-react";
import type { LintelScan } from "../../hooks/useLintelScan";
import type { RegionShape, WallCodeGroup } from "../../types";

interface WallMasonryLintelStepProps {
  ready: boolean;
  expanded: boolean;
  onToggle: () => void;
  dwgName: string | null;
  hasDwg: boolean;
  scan: LintelScan;
  shape: RegionShape;
  selecting: boolean;
  onSelectRegion: (shape: RegionShape) => void;
  onShapeChange: (shape: RegionShape) => void;
  onCancelRegion: () => void;
}

const FOCUS_RING =
  "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50";

const SHAPE_ACTIVE =
  "bg-white text-[#1E3A8A] dark:bg-slate-900 dark:text-[#60a5fa] shadow-sm";
const SHAPE_IDLE =
  "text-slate-500 dark:text-slate-400 hover:text-slate-700 dark:hover:text-slate-200 disabled:hover:text-slate-500 dark:disabled:hover:text-slate-400";

function findSharedSymbolPairs(groups: WallCodeGroup[]): string[] {
  const bySymbol = new Map<string, string[]>();
  for (const group of groups) {
    const code = group.code.trim();
    if (!code) continue;
    for (const s of group.symbols) {
      const key = `${s.layer}\0${s.pattern}`;
      const list = bySymbol.get(key) ?? [];
      if (!list.includes(code)) list.push(code);
      bySymbol.set(key, list);
    }
  }
  const pairs: string[] = [];
  for (const codes of bySymbol.values()) {
    if (codes.length >= 2) {
      const label = codes.join(" & ");
      if (!pairs.includes(label)) pairs.push(label);
    }
  }
  return pairs;
}

export function WallMasonryLintelStep({
  ready,
  expanded,
  onToggle,
  dwgName,
  hasDwg,
  scan,
  shape,
  selecting,
  onSelectRegion,
  onShapeChange,
  onCancelRegion,
}: WallMasonryLintelStepProps) {
  const rows = scan.rows;
  const scanning = scan.status === "scanning";
  const canScan = ready && hasDwg && !scanning;
  const exporting = scan.exportStatus === "exporting";
  const exportedName = scan.exportedPath
    ? scan.exportedPath.split(/[\\/]/).pop() || scan.exportedPath
    : null;
  const sharedPairs = findSharedSymbolPairs(scan.wallGroups);
  const badge = !ready
    ? "Chờ bước 1"
    : scanning
      ? "Đang quét"
      : scan.status === "error"
        ? "Lỗi"
        : scan.status === "done"
          ? `${rows.length} dòng`
          : "Chưa quét";

  return (
    <div className="space-y-2.5">
      {/* Step 2 header */}
      <button
        type="button"
        onClick={onToggle}
        aria-expanded={expanded}
        className={`w-full flex items-center justify-between gap-2 text-left rounded-md py-0.5 cursor-pointer ${FOCUS_RING}`}
      >
        <div className="flex items-center gap-2 min-w-0">
          <span
            className={`w-5 h-5 rounded-full grid place-items-center text-[11px] font-mono font-semibold shrink-0 ${
              ready
                ? "bg-[#1E3A8A]/10 text-[#1E3A8A] dark:bg-[#3b82f6]/15 dark:text-[#60a5fa]"
                : "bg-slate-100 text-slate-400 dark:bg-slate-800 dark:text-slate-500"
            }`}
          >
            2
          </span>
          <span className="min-w-0">
            <span
              className={`block text-[10px] uppercase tracking-wider leading-tight ${
                ready
                  ? "text-slate-400 dark:text-slate-500"
                  : "text-slate-400 dark:text-slate-600"
              }`}
            >
              Bước 2
            </span>
            <span
              className={`block text-xs font-semibold truncate ${
                ready
                  ? "text-slate-900 dark:text-slate-100"
                  : "text-slate-500 dark:text-slate-400"
              }`}
            >
              Khối lượng lanh tô
            </span>
          </span>
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          <span className="px-1.5 py-0.5 rounded-md text-[10px] font-medium bg-slate-100 text-slate-500 dark:bg-slate-800 dark:text-slate-400">
            {badge}
          </span>
          <ChevronDown
            className={`w-3.5 h-3.5 text-slate-400 dark:text-slate-500 transition-transform duration-150 ${
              expanded ? "rotate-0" : "-rotate-90"
            }`}
            strokeWidth={1.5}
          />
        </div>
      </button>

      {expanded && (
        <div className="space-y-3 pt-0.5">
          {!ready && (
            <p className="text-[11px] text-amber-700 dark:text-amber-400 bg-amber-50/80 dark:bg-amber-950/30 border border-amber-500/20 rounded-lg px-2.5 py-1.5">
              Hoàn thành Bước 1 (Data cửa) trước khi quét lanh tô.
            </p>
          )}

          {/* Data source: PDF is locked for now, DWG only */}
          <div className="space-y-2">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
                Nguồn dữ liệu
              </span>
              <div className="inline-flex items-center gap-0.5 p-0.5 rounded-lg bg-slate-100 dark:bg-slate-800/70">
                <button
                  type="button"
                  disabled
                  aria-disabled="true"
                  title="Tạm khóa — đang làm DWG trước"
                  className="h-7 px-2.5 rounded-md text-[11px] font-semibold inline-flex items-center gap-1 text-slate-400 dark:text-slate-600 cursor-not-allowed"
                >
                  <FileText className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
                  <span>PDF</span>
                  <Lock className="w-3 h-3 shrink-0" strokeWidth={1.5} />
                </button>
                <span className="h-7 px-2.5 inline-flex items-center gap-1 rounded-md text-[11px] font-semibold bg-white text-[#1E3A8A] dark:bg-slate-900 dark:text-[#60a5fa] shadow-sm">
                  <PenTool className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
                  <span>DWG</span>
                </span>
              </div>
            </div>

            {dwgName ? (
              <div
                title={dwgName}
                className="h-8 px-2.5 rounded-lg bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 flex items-center gap-1.5 text-xs"
              >
                <PenTool
                  className="w-3.5 h-3.5 text-[#1E3A8A] dark:text-[#60a5fa] shrink-0"
                  strokeWidth={1.5}
                />
                <span className="truncate font-medium text-slate-700 dark:text-slate-200">
                  {dwgName}
                </span>
              </div>
            ) : (
              <p className="text-[11px] text-slate-400 dark:text-slate-500">
                Chưa mở bản vẽ DWG nào
              </p>
            )}
          </div>

          {/* Wall code groups (default TNN & TNT, editable, + add custom code) */}
          <div className="space-y-1.5">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
                Mã tường (tự nhận 100 / 200)
              </span>
            </div>

            <div className="space-y-1.5">
              {scan.wallGroups.map((group) => {
                const isPicking = scan.pickingGroupId === group.id;
                return (
                  <div
                    key={group.id}
                    className={`rounded-lg border px-2 py-1.5 space-y-1.5 transition-colors ${
                      isPicking
                        ? "border-[#1E3A8A] dark:border-[#3b82f6] bg-[#1E3A8A]/[0.04] dark:bg-[#3b82f6]/10"
                        : "border-slate-200 dark:border-slate-800 bg-slate-50/70 dark:bg-slate-950/60"
                    }`}
                  >
                    <div className="flex items-center gap-1.5">
                      <input
                        type="text"
                        value={group.code}
                        disabled={!ready || scanning}
                        aria-label={`Tên mã tường ${group.code || group.id}`}
                        placeholder="VD: TVS"
                        onChange={(e) =>
                          scan.renameWallGroup(group.id, e.target.value.toUpperCase())
                        }
                        className={`w-20 h-7 px-2 rounded-md border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-xs font-mono font-semibold text-slate-800 dark:text-slate-100 placeholder:text-slate-400 disabled:opacity-50 ${FOCUS_RING}`}
                      />
                      <button
                        type="button"
                        disabled={!canScan}
                        aria-pressed={isPicking}
                        onClick={() => {
                          if (selecting) onCancelRegion();
                          scan.startPicking(group.id);
                        }}
                        className={`flex-1 h-7 px-2 inline-flex items-center justify-center gap-1 rounded-md text-[11px] font-semibold cursor-pointer disabled:opacity-45 disabled:cursor-default transition-colors ${FOCUS_RING} ${
                          isPicking
                            ? "bg-[#1E3A8A] text-white hover:bg-[#172e6e]"
                            : "border border-slate-900/[0.12] dark:border-white/[0.12] bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800"
                        }`}
                      >
                        <Pipette className="w-3 h-3 shrink-0" strokeWidth={1.6} />
                        <span className="truncate">
                          {isPicking ? "Huỷ (Esc)" : "Chọn kí hiệu"}
                        </span>
                      </button>
                      {scan.wallGroups.length > 1 && (
                        <button
                          type="button"
                          disabled={!ready || scanning}
                          title={`Xoá mã ${group.code || "này"}`}
                          aria-label={`Xoá mã ${group.code || group.id}`}
                          onClick={() => scan.removeWallGroup(group.id)}
                          className={`w-7 h-7 shrink-0 grid place-items-center rounded-md text-slate-400 hover:text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-950/40 cursor-pointer disabled:opacity-40 disabled:cursor-default ${FOCUS_RING}`}
                        >
                          <X className="w-3.5 h-3.5" strokeWidth={1.5} />
                        </button>
                      )}
                    </div>

                    {isPicking && (
                      <p className="text-[11px] text-[#1E3A8A] dark:text-[#60a5fa] leading-snug">
                        Bấm vào giữa nét gạch tường trên bản vẽ cho mã{" "}
                        <span className="font-mono font-semibold">
                          {group.code.trim() || "này"}
                        </span>
                        .
                      </p>
                    )}

                    {group.symbols.length > 0 ? (
                      <div className="space-y-1">
                        {group.symbols.map((sym, symIndex) => (
                          <div
                            key={`${sym.layer}/${sym.pattern}`}
                            className="flex items-center gap-1.5 text-[11px] bg-white dark:bg-slate-900 border border-slate-200/80 dark:border-slate-800 rounded-md px-2 py-0.5 text-slate-700 dark:text-slate-200"
                          >
                            <span className="font-medium shrink-0">{sym.pattern}</span>
                            <span
                              title={sym.layer}
                              className="truncate text-slate-400 dark:text-slate-500"
                            >
                              · {sym.layer}
                            </span>
                            <button
                              type="button"
                              aria-label={`Bỏ kí hiệu ${sym.pattern} layer ${sym.layer}`}
                              onClick={() => scan.removeWallSymbol(group.id, symIndex)}
                              className="ml-auto w-5 h-5 shrink-0 grid place-items-center rounded hover:bg-slate-100 dark:hover:bg-slate-800 text-slate-400 hover:text-slate-700 dark:hover:text-slate-200 cursor-pointer"
                            >
                              <X className="w-3 h-3" strokeWidth={1.5} />
                            </button>
                          </div>
                        ))}
                      </div>
                    ) : (
                      !isPicking && (
                        <p className="text-[10px] text-slate-400 dark:text-slate-500">
                          Chưa chọn kí hiệu tường
                        </p>
                      )
                    )}
                  </div>
                );
              })}
            </div>

            <button
              type="button"
              disabled={!ready || scanning}
              onClick={scan.addWallGroup}
              className={`w-full h-7 px-2.5 inline-flex items-center justify-center gap-1 rounded-lg text-[11px] font-semibold border border-dashed border-slate-300 dark:border-slate-700 text-slate-600 dark:text-slate-300 hover:bg-slate-50 dark:hover:bg-slate-800/60 cursor-pointer disabled:opacity-45 disabled:cursor-default ${FOCUS_RING}`}
            >
              <Plus className="w-3.5 h-3.5 shrink-0" strokeWidth={1.6} />
              <span>Thêm mã tường</span>
            </button>

            {sharedPairs.length > 0 && (
              <div className="flex items-start gap-1.5 rounded-lg bg-sky-50/80 dark:bg-sky-950/30 border border-sky-500/20 px-2.5 py-1.5 text-[11px] text-sky-800 dark:text-sky-300 leading-snug">
                <Info className="w-3.5 h-3.5 shrink-0 mt-0.5" strokeWidth={1.5} />
                <span>
                  Cùng mẫu hatch ({sharedPairs.join(", ")}) → tự tách tường bao ngoài / tường
                  trong khi quét.
                </span>
              </div>
            )}

            {scan.pickMessage && (
              <p className="text-[11px] text-amber-700 dark:text-amber-400 leading-snug">
                {scan.pickMessage}
              </p>
            )}
          </div>

          {/* Region picker & scan trigger */}
          <div className="space-y-2">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11px] text-slate-500 dark:text-slate-400">
                Vùng quét
              </span>
              <div className="inline-flex items-center gap-0.5 p-0.5 rounded-lg bg-slate-100 dark:bg-slate-800/70">
                <button
                  type="button"
                  disabled={selecting}
                  onClick={() => onShapeChange("rect")}
                  aria-pressed={shape === "rect"}
                  className={`h-7 px-2.5 rounded-md text-[11px] font-semibold cursor-pointer disabled:cursor-default disabled:opacity-45 ${FOCUS_RING} ${
                    shape === "rect" ? SHAPE_ACTIVE : SHAPE_IDLE
                  }`}
                >
                  Chữ nhật
                </button>
                <button
                  type="button"
                  disabled={selecting}
                  onClick={() => onShapeChange("polygon")}
                  aria-pressed={shape === "polygon"}
                  className={`h-7 px-2.5 rounded-md text-[11px] font-semibold cursor-pointer disabled:cursor-default disabled:opacity-45 ${FOCUS_RING} ${
                    shape === "polygon" ? SHAPE_ACTIVE : SHAPE_IDLE
                  }`}
                >
                  Đa giác
                </button>
              </div>
            </div>

            <div className="flex items-center gap-1.5">
              <button
                type="button"
                disabled={!canScan}
                onClick={() => onSelectRegion(shape)}
                className={`flex-1 h-8 px-3 inline-flex items-center justify-center gap-1.5 rounded-lg text-xs font-semibold bg-[#1E3A8A] text-white cursor-pointer disabled:opacity-45 disabled:cursor-default ${FOCUS_RING}`}
              >
                {scanning ? (
                  <Loader2
                    className="w-3.5 h-3.5 shrink-0 animate-spin"
                    strokeWidth={1.5}
                  />
                ) : (
                  <ScanLine className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
                )}
                <span>{scanning ? "Đang quét…" : "Quét lanh tô"}</span>
              </button>

              {scan.hasLastRegion && !selecting && (
                <button
                  type="button"
                  disabled={!canScan}
                  title="Quét lại vùng vừa khoanh với danh sách mã tường hiện tại"
                  onClick={scan.rescanLastRegion}
                  className={`h-8 px-2.5 inline-flex items-center justify-center gap-1 rounded-lg text-xs font-semibold border border-slate-900/[0.12] dark:border-white/[0.12] text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer disabled:opacity-45 disabled:cursor-default ${FOCUS_RING}`}
                >
                  <RefreshCw className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
                  <span>Quét lại</span>
                </button>
              )}
            </div>

            {selecting && (
              <div className="flex items-start justify-between gap-2 rounded-lg bg-[#1E3A8A]/5 dark:bg-[#3b82f6]/10 border border-[#1E3A8A]/15 dark:border-[#3b82f6]/20 px-2.5 py-1.5">
                <p className="text-[11px] text-slate-600 dark:text-slate-300 leading-relaxed">
                  {shape === "rect"
                    ? "Bấm 2 góc đối diện bao gồm mặt bằng & bảng CHI TIẾT LANH TÔ"
                    : "Bấm các đỉnh, bấm lại điểm đầu để đóng, chuột phải để lùi, Esc để huỷ"}
                </p>
                <button
                  type="button"
                  onClick={onCancelRegion}
                  className={`shrink-0 h-6 px-2 rounded-md text-[11px] font-semibold border border-slate-900/[0.12] dark:border-white/[0.12] text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer ${FOCUS_RING}`}
                >
                  Huỷ
                </button>
              </div>
            )}
          </div>

          {/* Lintel table */}
          <div className="space-y-1.5">
            <span className="block text-[11px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
              Bảng lanh tô
            </span>

            {scan.status === "error" && (
              <div className="flex items-start gap-2 p-2.5 rounded-lg bg-rose-50 dark:bg-rose-950/40 border border-rose-200 dark:border-rose-900 text-xs text-rose-700 dark:text-rose-300">
                <AlertTriangle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                <span className="break-words">{scan.error}</span>
              </div>
            )}

            {scan.status === "idle" && (
              <p className="text-[11px] text-slate-400 dark:text-slate-500 leading-relaxed">
                Chọn kí hiệu tường (nếu muốn tự ghép KH) rồi khoanh vùng chứa mặt bằng và bảng CHI
                TIẾT LANH TÔ.
              </p>
            )}

            {scan.status === "done" && rows.length === 0 && (
              <p className="text-[11px] text-slate-400 dark:text-slate-500 leading-relaxed">
                Không đọc được bảng chi tiết lanh tô nào trong vùng
              </p>
            )}

            {scan.status === "done" && rows.length > 0 && (
              <>
                <div className="rounded-lg border border-slate-200 dark:border-slate-700 overflow-x-auto">
                  <table className="w-full text-[11px] font-mono tabular-nums">
                    <thead className="bg-slate-50 dark:bg-slate-800/80 text-slate-500 dark:text-slate-400">
                      <tr>
                        <th className="text-center px-1.5 py-1 font-sans font-semibold">
                          TẦNG
                        </th>
                        <th className="text-center px-1.5 py-1 font-sans font-semibold">
                          KH
                        </th>
                        <th className="text-left px-1.5 py-1 font-sans font-semibold">
                          KT
                        </th>
                        <th className="text-right px-1.5 py-1 font-semibold whitespace-nowrap">
                          KL 1T
                        </th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-100 dark:divide-slate-800">
                      {rows.map((row, index) => (
                        <tr key={`${row.floor}-${row.kh}-${row.kt}-${index}`}>
                          <td className="px-1 py-1 text-center">
                            <input
                              type="text"
                              value={row.floor}
                              aria-label={`Tầng dòng ${index + 1}`}
                              placeholder="—"
                              onChange={(e) =>
                                scan.updateRow(index, {
                                  floor: e.target.value.toUpperCase(),
                                })
                              }
                              className={`w-10 px-1 py-0.5 text-center rounded border border-transparent hover:border-slate-200 dark:hover:border-slate-700 focus:border-[#1E3A8A] dark:focus:border-[#3b82f6] bg-transparent text-slate-700 dark:text-slate-200 ${FOCUS_RING}`}
                            />
                          </td>
                          <td className="px-1 py-1 text-center">
                            <input
                              type="text"
                              value={row.kh}
                              aria-label={`Kí hiệu tường dòng ${index + 1}`}
                              placeholder="—"
                              onChange={(e) =>
                                scan.updateRow(index, {
                                  kh: e.target.value.toUpperCase(),
                                })
                              }
                              className={`w-[66px] px-1 py-0.5 text-center rounded border hover:border-slate-200 dark:hover:border-slate-700 focus:border-[#1E3A8A] dark:focus:border-[#3b82f6] ${
                                row.kh
                                  ? "border-transparent bg-transparent text-slate-700 dark:text-slate-200"
                                  : "border-amber-300/70 dark:border-amber-700/60 bg-amber-50/50 dark:bg-amber-950/30 text-amber-700 dark:text-amber-300 placeholder:text-amber-500/70"
                              } ${FOCUS_RING}`}
                            />
                          </td>
                          <td className="px-1.5 py-1 font-sans font-medium text-slate-700 dark:text-slate-200 whitespace-nowrap">
                            {row.kt}
                          </td>
                          <td className="px-1.5 py-1 text-right text-slate-700 dark:text-slate-200 whitespace-nowrap">
                            {row.kl1t.toFixed(2)}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>

                <button
                  type="button"
                  disabled={exporting}
                  onClick={() => void scan.exportSheet()}
                  className={`w-full h-8 px-3 inline-flex items-center justify-center gap-1.5 rounded-lg text-xs font-semibold bg-[#1E3A8A] text-white cursor-pointer disabled:opacity-45 disabled:cursor-default ${FOCUS_RING}`}
                >
                  {exporting ? (
                    <Loader2
                      className="w-3.5 h-3.5 shrink-0 animate-spin"
                      strokeWidth={1.5}
                    />
                  ) : (
                    <FileSpreadsheet
                      className="w-3.5 h-3.5 shrink-0"
                      strokeWidth={1.5}
                    />
                  )}
                  <span>
                    {exporting ? "Đang xuất…" : "Xuất Excel (sheet Lanh tô)"}
                  </span>
                </button>

                {scan.exportStatus === "done" && exportedName && (
                  <p className="flex items-start gap-1.5 text-[11px] text-emerald-700 dark:text-emerald-400 leading-relaxed">
                    <CheckCircle2
                      className="w-3.5 h-3.5 shrink-0 mt-0.5"
                      strokeWidth={1.5}
                    />
                    <span className="break-words">
                      Đã ghi sheet "Lanh tô" vào {exportedName}
                    </span>
                  </p>
                )}

                {scan.exportStatus === "error" && (
                  <div className="flex items-start gap-2 p-2.5 rounded-lg bg-rose-50 dark:bg-rose-950/40 border border-rose-200 dark:border-rose-900 text-xs text-rose-700 dark:text-rose-300">
                    <AlertTriangle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                    <span className="break-words">{scan.exportError}</span>
                  </div>
                )}
              </>
            )}

            {scan.warnings.length > 0 && (
              <div className="rounded-lg bg-amber-50/80 dark:bg-amber-950/30 border border-amber-500/20 px-2.5 py-1.5 text-[11px] text-amber-700 dark:text-amber-400 space-y-1">
                <p className="font-semibold leading-relaxed">
                  Bỏ qua (không trong tường) / đối chiếu:
                </p>
                <ul className="space-y-0.5">
                  {scan.warnings.map((note, index) => (
                    <li key={`${note}-${index}`} className="break-words leading-snug">
                      {note}
                    </li>
                  ))}
                </ul>
              </div>
            )}

            {scan.incomplete.length > 0 && (
              <div className="rounded-lg bg-amber-50/80 dark:bg-amber-950/30 border border-amber-500/20 px-2.5 py-1.5 text-[11px] text-amber-700 dark:text-amber-400 space-y-1">
                <p className="font-semibold leading-relaxed">
                  Thiếu kích thước hoặc L/SL (không tính):
                </p>
                <ul className="space-y-0.5">
                  {scan.incomplete.map((name, index) => (
                    <li
                      key={`${name}-${index}`}
                      className="truncate font-mono tabular-nums"
                    >
                      {name}
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
