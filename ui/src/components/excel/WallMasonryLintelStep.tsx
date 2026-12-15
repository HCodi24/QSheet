import { useEffect, useState } from "react";
import {
  AlertTriangle,
  Check,
  CheckCircle2,
  ChevronDown,
  FileSpreadsheet,
  FileText,
  FolderOpen,
  Info,
  Loader2,
  PenTool,
  Pipette,
  Plus,
  Ruler,
  Trash2,
  X,
} from "lucide-react";
import type { LintelScan } from "../../hooks/useLintelScan";
import type { LintelTableRow, PdfInfo, RegionShape, WallCodeGroup } from "../../types";
import { PageRangeInput } from "../PageRangeInput";
import { RegionPicker } from "../RegionPicker";

interface WallMasonryLintelStepProps {
  ready: boolean;
  expanded: boolean;
  onToggle: () => void;
  openPdfs: PdfInfo[];
  dwgName: string | null;
  hasDwg: boolean;
  scan: LintelScan;
  shape: RegionShape;
  selecting: boolean;
  hasRegion: boolean;
  onSelectRegion: (shape: RegionShape) => void;
  onCancelRegion: () => void;
  onClearRegion: () => void;
}

const FOCUS_RING =
  "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50";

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

function FloorHeightCell({
  value,
  ariaLabel,
  onCommit,
}: {
  value: number | null | undefined;
  ariaLabel: string;
  onCommit: (next: number | null) => void;
}) {
  const formatted =
    value !== null && value !== undefined && Number.isFinite(value) && value > 0
      ? value.toFixed(2)
      : "";
  const [draft, setDraft] = useState(formatted);

  useEffect(() => {
    setDraft(formatted);
  }, [formatted]);

  const commit = () => {
    const cleaned = draft.trim().replace(",", ".");
    if (!cleaned) {
      if (value !== null && value !== undefined) onCommit(null);
      setDraft("");
      return;
    }
    const parsed = Number.parseFloat(cleaned);
    if (Number.isFinite(parsed) && parsed > 0) {
      const rounded = Math.round(parsed * 100) / 100;
      if (rounded !== value) onCommit(rounded);
      setDraft(rounded.toFixed(2));
    } else {
      setDraft(formatted);
    }
  };

  return (
    <input
      type="text"
      inputMode="decimal"
      value={draft}
      aria-label={ariaLabel}
      placeholder="—"
      onChange={(e) => setDraft(e.target.value.replace(/[^0-9.,]/g, ""))}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          e.currentTarget.blur();
        }
      }}
      className={`w-12 px-1 py-0.5 text-right rounded border border-transparent hover:border-slate-200 dark:hover:border-slate-700 focus:border-[#1E3A8A] dark:focus:border-[#3b82f6] bg-transparent text-slate-700 dark:text-slate-200 placeholder:text-slate-300 dark:placeholder:text-slate-600 ${FOCUS_RING}`}
    />
  );
}

function FloorCountCell({
  value,
  ariaLabel,
  onCommit,
}: {
  value: number;
  ariaLabel: string;
  onCommit: (next: number) => void;
}) {
  const safe = Math.max(1, Math.round(value || 1));
  const [draft, setDraft] = useState(String(safe));

  useEffect(() => {
    setDraft(String(safe));
  }, [safe]);

  const commit = () => {
    const parsed = Number.parseInt(draft.trim(), 10);
    if (Number.isFinite(parsed) && parsed >= 1 && parsed <= 99) {
      if (parsed !== safe) onCommit(parsed);
      setDraft(String(parsed));
    } else {
      setDraft(String(safe));
    }
  };

  return (
    <input
      type="text"
      inputMode="numeric"
      value={draft}
      aria-label={ariaLabel}
      onChange={(e) => setDraft(e.target.value.replace(/[^0-9]/g, ""))}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur();
      }}
      className={`w-8 px-1 py-0.5 text-center rounded border border-transparent hover:border-slate-200 dark:hover:border-slate-700 focus:border-[#1E3A8A] dark:focus:border-[#3b82f6] bg-transparent text-slate-700 dark:text-slate-200 ${FOCUS_RING}`}
    />
  );
}

function ResultTable({
  title,
  rows,
  isPilaster = false,
  onUpdateRow,
}: {
  title: string;
  rows: LintelTableRow[];
  isPilaster?: boolean;
  onUpdateRow: (
    index: number,
    patch: Partial<Pick<LintelTableRow, "floor" | "kh" | "floorCount" | "floorHeightM">>
  ) => void;
}) {
  return (
    <div className="space-y-1">
      <div className="flex items-center justify-between gap-2">
        <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
          {title}
        </span>
        <span className="text-[10px] font-mono tabular-nums text-slate-400 dark:text-slate-500">
          {rows.length} dòng
        </span>
      </div>
      <div className="rounded-lg border border-slate-200 dark:border-slate-700 overflow-x-auto">
        <table className="w-full text-[11px] font-mono tabular-nums">
          <thead className="bg-slate-50 dark:bg-slate-800/80 text-slate-500 dark:text-slate-400">
            <tr>
              <th className="text-center px-1.5 py-1 font-sans font-semibold">TẦNG</th>
              <th className="text-center px-1.5 py-1 font-sans font-semibold">KH</th>
              <th className="text-left px-1.5 py-1 font-sans font-semibold">KT</th>
              {isPilaster ? (
                <>
                  <th
                    title="Chiều cao tầng (m) — để trống nếu chưa quét"
                    className="text-right px-1.5 py-1 font-sans font-semibold whitespace-nowrap"
                  >
                    CAO TẦNG
                  </th>
                  <th
                    title="Số lượng bổ trụ nằm trong tường"
                    className="text-center px-1.5 py-1 font-sans font-semibold whitespace-nowrap"
                  >
                    SL
                  </th>
                  <th
                    title="Khối lượng 1 tầng = CHIỀU CAO BT × SL (GIAO DẦM/SÀN nhập trên Excel)"
                    className="text-right px-1.5 py-1 font-semibold whitespace-nowrap"
                  >
                    KL 1T
                  </th>
                  <th
                    title="Số tầng lặp lại (VD: T3-4 → 2)"
                    className="text-center px-1.5 py-1 font-sans font-semibold whitespace-nowrap"
                  >
                    ST
                  </th>
                  <th
                    title="Tổng khối lượng = KL 1T × ST"
                    className="text-right px-1.5 py-1 font-semibold whitespace-nowrap"
                  >
                    TỔNG KL
                  </th>
                </>
              ) : (
                <th className="text-right px-1.5 py-1 font-semibold whitespace-nowrap">KL 1T</th>
              )}
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100 dark:divide-slate-800">
            {rows.map((row, index) => {
              const st = Math.max(1, Math.round(row.floorCount || 1));
              const hasHeight =
                row.floorHeightM !== null &&
                row.floorHeightM !== undefined &&
                Number.isFinite(row.floorHeightM) &&
                row.floorHeightM > 0;
              const beamSlab =
                row.beamSlabM !== null &&
                row.beamSlabM !== undefined &&
                Number.isFinite(row.beamSlabM) &&
                row.beamSlabM > 0
                  ? row.beamSlabM
                  : 0;
              const netHeight = hasHeight ? Math.max(0, row.floorHeightM! - beamSlab) : null;
              const pilasterKl1t = netHeight !== null ? netHeight * row.count : null;
              const pilasterTotalKl = pilasterKl1t !== null ? pilasterKl1t * st : null;
              return (
                <tr key={`${title}-${row.floor}-${row.kh}-${row.kt}-${index}`}>
                  <td className="px-1 py-1 text-center">
                    <input
                      type="text"
                      value={row.floor}
                      aria-label={`${title} tầng dòng ${index + 1}`}
                      placeholder="—"
                      onChange={(e) =>
                        onUpdateRow(index, {
                          floor: e.target.value.toUpperCase(),
                        })
                      }
                      style={{ width: `${Math.max(4, Math.min(15, row.floor.length + 1))}ch` }}
                      title={row.floor || undefined}
                      className={`px-1 py-0.5 text-center rounded border border-transparent hover:border-slate-200 dark:hover:border-slate-700 focus:border-[#1E3A8A] dark:focus:border-[#3b82f6] bg-transparent text-slate-700 dark:text-slate-200 ${FOCUS_RING}`}
                    />
                  </td>
                  <td className="px-1 py-1 text-center">
                    <input
                      type="text"
                      value={row.kh}
                      aria-label={`${title} kí hiệu tường dòng ${index + 1}`}
                      placeholder="—"
                      onChange={(e) =>
                        onUpdateRow(index, {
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
                  {isPilaster ? (
                    <>
                      <td className="px-1 py-1 text-right">
                        <FloorHeightCell
                          value={row.floorHeightM}
                          ariaLabel={`${title} cao tầng dòng ${index + 1}`}
                          onCommit={(floorHeightM) => onUpdateRow(index, { floorHeightM })}
                        />
                      </td>
                      <td className="px-1.5 py-1 text-center text-slate-700 dark:text-slate-200 whitespace-nowrap">
                        {row.count}
                      </td>
                      <td className="px-1.5 py-1 text-right text-slate-700 dark:text-slate-200 whitespace-nowrap">
                        {pilasterKl1t !== null ? pilasterKl1t.toFixed(2) : "—"}
                      </td>
                      <td className="px-1 py-1 text-center">
                        <FloorCountCell
                          value={st}
                          ariaLabel={`${title} số tầng dòng ${index + 1}`}
                          onCommit={(floorCount) => onUpdateRow(index, { floorCount })}
                        />
                      </td>
                      <td className="px-1.5 py-1 text-right font-semibold text-slate-800 dark:text-slate-100 whitespace-nowrap">
                        {pilasterTotalKl !== null ? pilasterTotalKl.toFixed(2) : "—"}
                      </td>
                    </>
                  ) : (
                    <td className="px-1.5 py-1 text-right text-slate-700 dark:text-slate-200 whitespace-nowrap">
                      {row.kl1t.toFixed(2)}
                    </td>
                  )}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {isPilaster && (
        <p className="text-[10px] text-slate-400 dark:text-slate-500 leading-snug">
          Excel xuất đủ 10 cột (cột GIAO DẦM/SÀN để trống; CHIỀU CAO BT, KL 1T, TỔNG KL có sẵn
          công thức).
        </p>
      )}
    </div>
  );
}

function PilasterFloorHeightCard({
  openPdfs,
  pilasterRows,
  scan,
}: {
  openPdfs: PdfInfo[];
  pilasterRows: LintelTableRow[];
  scan: LintelScan;
}) {
  const scanningHeights = scan.floorHeightStatus === "scanning";
  const pdf = scan.floorHeightPdf;
  const pageCount = Math.max(1, pdf?.pageCount ?? 1);

  // Summarize ONLY the floors currently present in the Bổ trụ table.
  const floorSummary = new Map<string, number | null>();
  for (const row of pilasterRows) {
    const f = row.floor.trim();
    if (!f) continue;
    const prev = floorSummary.get(f);
    const val =
      row.floorHeightM !== null &&
      row.floorHeightM !== undefined &&
      Number.isFinite(row.floorHeightM) &&
      row.floorHeightM > 0
        ? row.floorHeightM
        : null;
    if (prev === undefined || (prev === null && val !== null)) {
      floorSummary.set(f, val);
    }
  }
  const matchedEntries = Array.from(floorSummary.entries()).filter(
    (entry): entry is [string, number] => entry[1] !== null
  );
  const missingFloors = Array.from(floorSummary.entries())
    .filter((entry) => entry[1] === null)
    .map(([floor]) => floor);

  return (
    <div className="rounded-lg border border-slate-200/90 dark:border-slate-700/80 bg-slate-50/70 dark:bg-slate-800/40 p-2 space-y-2">
      <div className="flex items-center justify-between gap-2">
        <span className="inline-flex items-center gap-1.5 min-w-0 text-[11px] font-semibold uppercase tracking-wider text-slate-600 dark:text-slate-300">
          <Ruler
            className="w-3.5 h-3.5 text-[#1E3A8A] dark:text-[#60a5fa] shrink-0"
            strokeWidth={1.5}
          />
          <span className="truncate">Cao tầng (tuỳ chọn)</span>
        </span>

        <div className="flex items-center gap-1 shrink-0">
          <div className="inline-flex items-center rounded-md bg-slate-200/70 dark:bg-slate-900/80 p-0.5 text-[10px] font-semibold">
            <span className="px-1.5 py-0.5 rounded bg-white dark:bg-slate-800 text-[#1E3A8A] dark:text-[#60a5fa] shadow-xs">
              PDF
            </span>
            <span
              title="Quét cao tầng từ DWG sẽ bổ sung tiếp"
              className="px-1.5 py-0.5 text-slate-400 dark:text-slate-500 cursor-default select-none"
            >
              DWG
            </span>
          </div>
          {matchedEntries.length > 0 && (
            <button
              type="button"
              onClick={scan.clearFloorHeights}
              disabled={scanningHeights}
              title="Xoá cao tầng đã quét (vẫn giữ cột trong sheet)"
              aria-label="Xoá cao tầng đã quét"
              className={`w-6 h-6 grid place-items-center rounded-md text-slate-400 hover:text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-950/40 dark:hover:text-rose-400 cursor-pointer transition-colors duration-150 ${FOCUS_RING}`}
            >
              <Trash2 className="w-3 h-3" strokeWidth={1.5} />
            </button>
          )}
        </div>
      </div>

      {!pdf ? (
        <button
          type="button"
          onClick={() => void scan.pickFloorHeightPdf()}
          className={`w-full h-8 px-2.5 inline-flex items-center justify-center gap-1.5 rounded-lg text-[11px] font-semibold border border-dashed border-slate-300 dark:border-slate-700 bg-white/70 dark:bg-slate-900/50 text-slate-700 dark:text-slate-200 hover:border-[#1E3A8A]/50 hover:text-[#1E3A8A] dark:hover:border-[#3b82f6]/50 dark:hover:text-[#60a5fa] cursor-pointer transition-colors duration-150 ${FOCUS_RING}`}
        >
          <FileText className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
          <span>Chọn PDF mặt cắt / mặt đứng…</span>
        </button>
      ) : (
        <div className="space-y-1.5">
          <div className="flex items-center gap-1.5">
            {openPdfs.length > 1 && openPdfs.some((p) => p.path === pdf.path) ? (
              <select
                aria-label="Chọn file PDF mặt cắt cao tầng"
                value={pdf.path}
                onChange={(e) => {
                  const found = openPdfs.find((p) => p.path === e.target.value);
                  if (found) scan.selectFloorHeightPdf(found);
                }}
                className={`flex-1 min-w-0 h-7 px-2 rounded-md text-[11px] bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-700 text-slate-800 dark:text-slate-100 ${FOCUS_RING}`}
              >
                {openPdfs.map((item) => (
                  <option key={item.path} value={item.path}>
                    {item.name} ({item.pageCount} tr.)
                  </option>
                ))}
              </select>
            ) : (
              <div
                title={pdf.path}
                className="flex-1 min-w-0 h-7 px-2 rounded-md bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-700 flex items-center gap-1.5 text-[11px]"
              >
                <FileText
                  className="w-3 h-3 text-[#1E3A8A] dark:text-[#60a5fa] shrink-0"
                  strokeWidth={1.5}
                />
                <span className="truncate font-medium text-slate-700 dark:text-slate-200">
                  {pdf.name}
                </span>
                <span className="ml-auto font-mono tabular-nums text-[10px] text-slate-400 shrink-0">
                  {pdf.pageCount} tr.
                </span>
              </div>
            )}

            <button
              type="button"
              onClick={() => void scan.pickFloorHeightPdf()}
              disabled={scanningHeights}
              title="Chọn file PDF khác"
              aria-label="Chọn file PDF mặt cắt khác"
              className={`h-7 px-2 inline-flex items-center gap-1 rounded-md text-[11px] font-medium border border-slate-900/[0.12] dark:border-white/[0.12] bg-white dark:bg-slate-900 text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800 disabled:opacity-45 cursor-pointer disabled:cursor-default shrink-0 transition-colors duration-150 ${FOCUS_RING}`}
            >
              <FolderOpen className="w-3 h-3" strokeWidth={1.5} />
              <span>Đổi</span>
            </button>
          </div>

          <PageRangeInput
            range={scan.floorHeightRange}
            pageCount={pageCount}
            onChange={scan.setFloorHeightRange}
          />

          <button
            type="button"
            disabled={scanningHeights}
            onClick={() => void scan.scanFloorHeightsPdf()}
            className={`w-full h-7 px-2.5 inline-flex items-center justify-center gap-1.5 rounded-md text-[11px] font-semibold border border-[#1E3A8A]/30 dark:border-[#3b82f6]/40 bg-[#1E3A8A]/[0.08] hover:bg-[#1E3A8A]/[0.14] dark:bg-[#3b82f6]/15 dark:hover:bg-[#3b82f6]/25 text-[#1E3A8A] dark:text-[#93c5fd] cursor-pointer disabled:opacity-45 disabled:cursor-default transition-colors duration-150 ${FOCUS_RING}`}
          >
            {scanningHeights ? (
              <Loader2 className="w-3 h-3 shrink-0 animate-spin" strokeWidth={1.6} />
            ) : (
              <Ruler className="w-3 h-3 shrink-0" strokeWidth={1.6} />
            )}
            <span>
              {scanningHeights
                ? "Đang quét cao tầng…"
                : scan.hasScannedFloorHeights
                  ? "Quét lại cao tầng (PDF)"
                  : "Quét cao tầng (PDF)"}
            </span>
          </button>
        </div>
      )}

      {scan.floorHeightStatus === "done" && matchedEntries.length > 0 && (
        <p className="text-[11px] text-emerald-700 dark:text-emerald-400 leading-snug">
          Đã lấy:{" "}
          <span className="font-mono font-semibold">
            {matchedEntries.map(([f, h]) => `${f} (${h.toFixed(2)} m)`).join(", ")}
          </span>
          {scan.floorHeightUsedOcr ? " · OCR" : ""}
        </p>
      )}

      {scan.floorHeightStatus === "done" && missingFloors.length > 0 && (
        <p className="text-[11px] text-amber-700 dark:text-amber-400 leading-snug">
          Chưa thấy cao độ trên trang này cho:{" "}
          <span className="font-mono font-semibold">{missingFloors.join(", ")}</span> (có thể nhập
          tay trực tiếp ở cột CAO TẦNG).
        </p>
      )}

      {scan.floorHeightStatus === "error" && scan.floorHeightError && (
        <p className="text-[11px] text-rose-600 dark:text-rose-400 leading-snug break-words">
          {scan.floorHeightError}
        </p>
      )}
    </div>
  );
}

export function WallMasonryLintelStep({
  ready,
  expanded,
  onToggle,
  openPdfs,
  dwgName,
  hasDwg,
  scan,
  shape,
  selecting,
  hasRegion,
  onSelectRegion,
  onCancelRegion,
  onClearRegion,
}: WallMasonryLintelStepProps) {
  const rows = scan.rows;
  const pilasterRows = scan.pilasterRows;
  const hasAnyRows = rows.length > 0 || pilasterRows.length > 0;
  const scanning = scan.status === "scanning";
  const canScan = ready && hasDwg && !scanning;
  const exporting = scan.exportStatus === "exporting";
  const exportedName = scan.exportedPath
    ? scan.exportedPath.split(/[\\/]/).pop() || scan.exportedPath
    : null;
  const sharedPairs = findSharedSymbolPairs(scan.wallGroups);
  const showResults =
    hasAnyRows ||
    scan.status !== "idle" ||
    scan.warnings.length > 0 ||
    scan.incomplete.length > 0;
  const doneBadge =
    rows.length > 0 && pilasterRows.length > 0
      ? `${rows.length} LT · ${pilasterRows.length} BT`
      : rows.length > 0
        ? `${rows.length} LT`
        : pilasterRows.length > 0
          ? `${pilasterRows.length} BT`
          : "0 dòng";
  const badge = !ready
    ? "Chờ bước 1"
    : scanning
      ? "Đang quét"
      : scan.status === "error"
        ? "Lỗi"
        : hasAnyRows || scan.status === "done"
          ? doneBadge
          : "Chưa quét";
  const exportLabel = exporting
    ? "Đang xuất…"
    : rows.length > 0 && pilasterRows.length > 0
      ? "Xuất Excel (Lanh tô & Bổ trụ)"
      : pilasterRows.length > 0
        ? "Xuất Excel (sheet Bổ trụ)"
        : "Xuất Excel (sheet Lanh tô)";
  const exportedSheetsLabel =
    scan.exportedSheets.length > 0
      ? scan.exportedSheets.map((s) => `"${s}"`).join(" & ")
      : '"Lanh tô"';

  return (
    <div className="space-y-2.5">
      {/* Step 2 header (1 line, aligned with Steps 1 & 3) */}
      <button
        type="button"
        onClick={onToggle}
        aria-expanded={expanded}
        className={`w-full flex items-center justify-between gap-2 text-left rounded-md py-0.5 cursor-pointer ${FOCUS_RING}`}
      >
        <div className="flex items-center gap-2 min-w-0">
          <span
            className={`w-5 h-5 rounded-full grid place-items-center text-[11px] font-mono font-semibold shrink-0 ${
              hasAnyRows
                ? "bg-emerald-600 text-white"
                : ready
                  ? "bg-[#1E3A8A]/10 text-[#1E3A8A] dark:bg-[#3b82f6]/15 dark:text-[#60a5fa]"
                  : "bg-slate-100 text-slate-400 dark:bg-slate-800 dark:text-slate-500"
            }`}
          >
            {hasAnyRows ? <Check className="w-3 h-3" strokeWidth={2.5} /> : "2"}
          </span>
          <span
            className={`text-xs font-semibold truncate ${
              ready
                ? "text-slate-900 dark:text-slate-100"
                : "text-slate-500 dark:text-slate-400"
            }`}
          >
            Lanh tô bổ trụ
          </span>
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          <span
            className={`px-1.5 py-0.5 rounded-md text-[10px] font-medium ${
              hasAnyRows && !scanning && scan.status !== "error"
                ? "bg-emerald-50 text-emerald-700 dark:bg-emerald-950/50 dark:text-emerald-300 font-mono tabular-nums font-semibold"
                : "bg-slate-100 text-slate-500 dark:bg-slate-800 dark:text-slate-400"
            }`}
          >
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
        <div className="space-y-2.5 pt-0.5">
          {!ready && (
            <p className="text-[11px] text-amber-700 dark:text-amber-400 bg-amber-50/80 dark:bg-amber-950/30 border border-amber-500/20 rounded-lg px-2.5 py-1.5">
              Hoàn thành Bước 1 (Data cửa) trước khi quét.
            </p>
          )}

          {/* Active or last-scanned DWG file (single compact row) */}
          {dwgName || scan.scannedDwgName ? (
            <div
              title={dwgName ?? scan.scannedDwgName ?? undefined}
              className="h-8 px-2.5 rounded-lg bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 flex items-center gap-1.5 text-xs"
            >
              <PenTool
                className="w-3.5 h-3.5 text-[#1E3A8A] dark:text-[#60a5fa] shrink-0"
                strokeWidth={1.5}
              />
              <span className="truncate font-medium text-slate-700 dark:text-slate-200">
                {dwgName ?? scan.scannedDwgName}
              </span>
              <span className="ml-auto font-mono text-[10px] font-semibold uppercase text-slate-400 shrink-0">
                {dwgName ? "DWG" : "Đã quét"}
              </span>
            </div>
          ) : (
            <div className="h-8 px-2.5 rounded-lg border border-dashed border-slate-200 dark:border-slate-800 flex items-center gap-1.5 text-[11px] text-slate-400 dark:text-slate-500">
              <PenTool className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
              <span className="truncate">Chưa mở bản vẽ DWG</span>
            </div>
          )}

          {/* Existing floors already loaded from Excel or scanned in previous regions */}
          {scan.floorGroups.length > 0 && (
            <div className="rounded-lg border border-emerald-500/25 bg-emerald-50/70 dark:bg-emerald-950/25 px-2.5 py-2 space-y-1.5">
              <div className="flex items-center justify-between gap-2 text-[11px]">
                <span className="inline-flex items-center gap-1.5 font-semibold text-emerald-800 dark:text-emerald-300 min-w-0">
                  <CheckCircle2 className="w-3.5 h-3.5 shrink-0" strokeWidth={1.75} />
                  <span className="truncate">Đã có {scan.totalFloorCount} tầng</span>
                </span>
                {scan.loadedWorkbookName && (
                  <span
                    title={`Đã nạp từ ${scan.loadedWorkbookName}`}
                    className="text-[10px] text-emerald-700/80 dark:text-emerald-400/80 truncate max-w-[140px]"
                  >
                    từ file Excel
                  </span>
                )}
              </div>

              <div className="flex flex-wrap gap-1">
                {scan.floorGroups.map((fg) => (
                  <span
                    key={fg.label}
                    title={
                      fg.expandedKeys.length > 1
                        ? `${fg.label} (${fg.expandedKeys.join(", ")})`
                        : fg.label
                    }
                    className="inline-flex items-center gap-1 rounded-md bg-white dark:bg-slate-900 border border-emerald-500/30 pl-2 pr-1 py-0.5 text-[11px] font-mono font-semibold text-emerald-800 dark:text-emerald-200"
                  >
                    <span>{fg.label}</span>
                    <button
                      type="button"
                      disabled={scanning}
                      title={`Xoá dữ liệu ${fg.label}`}
                      aria-label={`Xoá dữ liệu tầng ${fg.label}`}
                      onClick={() => scan.removeFloor(fg.label)}
                      className="w-4 h-4 grid place-items-center rounded text-emerald-600/70 hover:text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-950/40 cursor-pointer disabled:opacity-40"
                    >
                      <X className="w-2.5 h-2.5" strokeWidth={1.8} />
                    </button>
                  </span>
                ))}
              </div>

              <p className="text-[10px] text-emerald-800/75 dark:text-emerald-300/75 leading-snug">
                Quét thêm vùng mới sẽ tự ghép thêm tầng, giữ nguyên các tầng đã có.
              </p>
            </div>
          )}

          {/* Wall code groups (compact list, + Thêm inline on header) */}
          <div className="space-y-1.5">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
                Mã tường{" "}
                <span className="font-normal normal-case tracking-normal text-slate-400 dark:text-slate-500">
                  (tự nhận 100/200)
                </span>
              </span>
              <button
                type="button"
                disabled={!ready || scanning}
                onClick={scan.addWallGroup}
                className={`h-6 px-1.5 inline-flex items-center gap-0.5 rounded-md text-[11px] font-semibold text-[#1E3A8A] dark:text-[#60a5fa] hover:bg-[#1E3A8A]/[0.08] dark:hover:bg-[#3b82f6]/15 cursor-pointer disabled:opacity-45 disabled:cursor-default transition-colors ${FOCUS_RING}`}
              >
                <Plus className="w-3 h-3 shrink-0" strokeWidth={2} />
                <span>Thêm</span>
              </button>
            </div>

            <div className="rounded-lg border border-slate-200 dark:border-slate-800 divide-y divide-slate-200/80 dark:divide-slate-800 bg-slate-50/50 dark:bg-slate-950/40 overflow-hidden">
              {scan.wallGroups.map((group) => {
                const isPicking = scan.pickingGroupId === group.id;
                return (
                  <div
                    key={group.id}
                    className={`px-1.5 py-1.5 space-y-1 transition-colors ${
                      isPicking ? "bg-[#1E3A8A]/[0.05] dark:bg-[#3b82f6]/10" : ""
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
                        className={`w-16 h-7 px-1.5 rounded-md border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-xs font-mono font-semibold text-slate-800 dark:text-slate-100 placeholder:text-slate-400 disabled:opacity-50 ${FOCUS_RING}`}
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
                          {isPicking
                            ? "Huỷ (Esc)"
                            : group.symbols.length > 0
                              ? "+ Kí hiệu"
                              : "Chọn kí hiệu"}
                        </span>
                      </button>
                      {scan.wallGroups.length > 1 && (
                        <button
                          type="button"
                          disabled={!ready || scanning}
                          title={`Xoá mã ${group.code || "này"}`}
                          aria-label={`Xoá mã ${group.code || group.id}`}
                          onClick={() => scan.removeWallGroup(group.id)}
                          className={`w-6 h-7 shrink-0 grid place-items-center rounded-md text-slate-400 hover:text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-950/40 cursor-pointer disabled:opacity-40 disabled:cursor-default ${FOCUS_RING}`}
                        >
                          <X className="w-3.5 h-3.5" strokeWidth={1.5} />
                        </button>
                      )}
                    </div>

                    {isPicking && (
                      <p className="text-[11px] text-[#1E3A8A] dark:text-[#60a5fa] leading-snug px-0.5">
                        Bấm vào nét gạch tường trên bản vẽ cho mã{" "}
                        <span className="font-mono font-semibold">
                          {group.code.trim() || "này"}
                        </span>
                        .
                      </p>
                    )}

                    {group.symbols.length > 0 && (
                      <div className="flex flex-wrap gap-1 pt-0.5">
                        {group.symbols.map((sym, symIndex) => (
                          <span
                            key={`${sym.layer}/${sym.pattern}`}
                            title={`${sym.pattern} · ${sym.layer}`}
                            className="inline-flex items-center gap-1 max-w-full rounded bg-white dark:bg-slate-900 border border-slate-200/80 dark:border-slate-700/80 pl-1.5 pr-0.5 py-0.5 text-[10px] text-slate-700 dark:text-slate-200"
                          >
                            <span className="font-medium shrink-0">{sym.pattern}</span>
                            <span className="truncate text-slate-400 dark:text-slate-500">
                              · {sym.layer}
                            </span>
                            <button
                              type="button"
                              aria-label={`Bỏ kí hiệu ${sym.pattern} layer ${sym.layer}`}
                              onClick={() => scan.removeWallSymbol(group.id, symIndex)}
                              className="w-4 h-4 shrink-0 grid place-items-center rounded hover:bg-slate-100 dark:hover:bg-slate-800 text-slate-400 hover:text-slate-700 dark:hover:text-slate-200 cursor-pointer"
                            >
                              <X className="w-2.5 h-2.5" strokeWidth={1.6} />
                            </button>
                          </span>
                        ))}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>

            {sharedPairs.length > 0 && (
              <div className="flex items-start gap-1.5 rounded-lg bg-sky-50/80 dark:bg-sky-950/30 border border-sky-500/20 px-2.5 py-1.5 text-[11px] text-sky-800 dark:text-sky-300 leading-snug">
                <Info className="w-3.5 h-3.5 shrink-0 mt-0.5" strokeWidth={1.5} />
                <span>
                  Cùng mẫu hatch ({sharedPairs.join(", ")}) → tự tách tường bao ngoài / tường
                  trong.
                </span>
              </div>
            )}

            {scan.pickMessage && (
              <p className="text-[11px] text-amber-700 dark:text-amber-400 leading-snug">
                {scan.pickMessage}
              </p>
            )}
          </div>

          {/* Region picker (shared component with PaintWallSection) */}
          <RegionPicker
            label="Vùng quét"
            shape={shape}
            selecting={selecting}
            hasRegion={hasRegion}
            disabled={!canScan}
            busy={scanning}
            onSelectRegion={onSelectRegion}
            onCancelRegion={onCancelRegion}
            onClearRegion={onClearRegion}
            hint={
              scanning ? (
                <>
                  <Loader2
                    className="w-3.5 h-3.5 shrink-0 animate-spin text-[#1E3A8A] dark:text-[#60a5fa]"
                    strokeWidth={1.5}
                  />
                  <span className="text-slate-600 dark:text-slate-300">
                    Đang quét lanh tô &amp; bổ trụ trong vùng…
                  </span>
                </>
              ) : selecting ? (
                shape === "rect" ? (
                  "Bấm hai góc đối diện của khu vực cần quét."
                ) : (
                  "Bấm từng điểm quanh khu vực cần quét, bấm lại điểm đầu để đóng vùng."
                )
              ) : hasRegion ? (
                "Đã chọn vùng — đổi mã tường sẽ tự quét lại."
              ) : (
                "Khoanh vùng chứa mặt bằng & bảng chi tiết lanh tô, bổ trụ để quét."
              )
            }
          />

          {/* Lintel & Pilaster results (only shown once scanned or when notices exist) */}
          {showResults && (
            <div className="space-y-2">
              {scan.status === "error" && (
                <div className="flex items-start gap-2 p-2.5 rounded-lg bg-rose-50 dark:bg-rose-950/40 border border-rose-200 dark:border-rose-900 text-xs text-rose-700 dark:text-rose-300">
                  <AlertTriangle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                  <span className="break-words">{scan.error}</span>
                </div>
              )}

              {scan.status === "done" && !hasAnyRows && (
                <p className="text-[11px] text-slate-400 dark:text-slate-500 leading-relaxed">
                  Không đọc được bảng chi tiết lanh tô hoặc bổ trụ nào trong vùng
                </p>
              )}

              {hasAnyRows && (
                <>
                  {rows.length > 0 && (
                    <ResultTable title="Lanh tô" rows={rows} onUpdateRow={scan.updateRow} />
                  )}

                  {pilasterRows.length > 0 && (
                    <>
                      <ResultTable
                        title="Bổ trụ"
                        rows={pilasterRows}
                        isPilaster
                        onUpdateRow={scan.updatePilasterRow}
                      />
                      <PilasterFloorHeightCard
                        openPdfs={openPdfs}
                        pilasterRows={pilasterRows}
                        scan={scan}
                      />
                    </>
                  )}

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
                    <span>{exportLabel}</span>
                  </button>

                  {scan.exportStatus === "done" && exportedName && (
                    <p className="flex items-start gap-1.5 text-[11px] text-emerald-700 dark:text-emerald-400 leading-relaxed">
                      <CheckCircle2
                        className="w-3.5 h-3.5 shrink-0 mt-0.5"
                        strokeWidth={1.5}
                      />
                      <span className="break-words">
                        Đã ghi sheet {exportedSheetsLabel} vào {exportedName}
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
          )}
        </div>
      )}
    </div>
  );
}
