import {
  ChevronLeft,
  ChevronRight,
  Compass,
  FileSpreadsheet,
  FileText,
  Maximize2,
  Moon,
  Pentagon,
  Sun,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import type { ActiveDoc } from "../types";

interface TopBarProps {
  doc: ActiveDoc;
  pageIndex: number;
  zoom: number;
  drawingRegion: boolean;
  dark: boolean;
  isNative: boolean;
  loading: boolean;
  onOpenPdf: () => void;
  onOpenDwg: () => void;
  onChangePage: (index: number) => void;
  onZoomIn: () => void;
  onZoomOut: () => void;
  onFitView: () => void;
  onToggleRegion: () => void;
  onToggleTheme: () => void;
}

export function TopBar({
  doc,
  pageIndex,
  zoom,
  drawingRegion,
  dark,
  isNative,
  loading,
  onOpenPdf,
  onOpenDwg,
  onChangePage,
  onZoomIn,
  onZoomOut,
  onFitView,
  onToggleRegion,
  onToggleTheme,
}: TopBarProps) {
  const isPdf = doc.kind === "pdf";
  const pageCount = isPdf ? doc.info.pageCount : 0;
  const activeName =
    doc.kind === "pdf"
      ? doc.info.name
      : doc.kind === "dwg"
      ? doc.data.name
      : null;

  return (
    <header className="h-[52px] shrink-0 flex items-center justify-between gap-3 px-3.5 bg-white dark:bg-slate-900 border-b border-slate-200 dark:border-slate-800 select-none z-20">
      {/* Brand + Open File Controls */}
      <div className="flex items-center gap-3 min-w-0">
        <div className="flex items-center gap-2.5 pr-3 border-r border-slate-200 dark:border-slate-800">
          <img
            src="/qsheet-icon.svg"
            alt="QSheet"
            className="w-7 h-7 rounded-md shrink-0"
          />
          <div className="leading-none">
            <div className="text-[15px] font-extrabold tracking-tight text-slate-900 dark:text-slate-50">
              Q<span className="text-[#1E3A8A] dark:text-emerald-400">Sheet</span>
            </div>
            <div className="text-[10px] font-medium text-slate-400 tracking-wide">
              {isNative ? "DESKTOP" : "PREVIEW"}
            </div>
          </div>
        </div>

        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={onOpenPdf}
            className="inline-flex items-center gap-1.5 h-8 px-3 rounded-lg text-xs font-semibold bg-[#1E3A8A] hover:bg-[#172e6e] active:scale-[0.99] text-white transition cursor-pointer shadow-xs"
          >
            <FileText className="w-3.5 h-3.5" />
            Mở PDF
          </button>
          <button
            type="button"
            onClick={onOpenDwg}
            className="inline-flex items-center gap-1.5 h-8 px-3 rounded-lg text-xs font-semibold bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 text-slate-700 dark:text-slate-200 transition cursor-pointer"
          >
            <Compass className="w-3.5 h-3.5" />
            Mở DWG
          </button>
        </div>

        {activeName && (
          <div
            title={activeName}
            className="hidden lg:flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-slate-100 dark:bg-slate-800/80 border border-slate-200/80 dark:border-slate-700/70 max-w-[260px]"
          >
            <FileSpreadsheet className="w-3.5 h-3.5 text-emerald-600 dark:text-emerald-400 shrink-0" />
            <span className="text-xs font-medium text-slate-700 dark:text-slate-200 truncate">
              {activeName}
            </span>
          </div>
        )}
      </div>

      {/* Center: Page Navigation & Zoom */}
      <div className="flex items-center gap-2">
        {isPdf && (
          <div className="flex items-center gap-1 bg-slate-100 dark:bg-slate-800 rounded-lg p-0.5 border border-slate-200/80 dark:border-slate-700">
            <button
              type="button"
              disabled={pageIndex <= 0 || loading}
              onClick={() => onChangePage(pageIndex - 1)}
              className="w-7 h-7 grid place-items-center rounded-md text-slate-600 dark:text-slate-300 hover:bg-white dark:hover:bg-slate-700 disabled:opacity-35 transition cursor-pointer disabled:cursor-default"
              title="Trang trước"
            >
              <ChevronLeft className="w-4 h-4" />
            </button>
            <div className="flex items-center gap-1 px-1.5 text-xs font-mono tabular-nums text-slate-700 dark:text-slate-200">
              <input
                type="number"
                min={1}
                max={pageCount}
                value={pageIndex + 1}
                onChange={(e) => {
                  const n = Number(e.target.value);
                  if (Number.isFinite(n) && n >= 1 && n <= pageCount) {
                    onChangePage(n - 1);
                  }
                }}
                className="w-11 h-6 text-center bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-700 rounded text-xs font-semibold focus:outline-none focus:ring-2 focus:ring-emerald-500/40"
              />
              <span className="text-slate-400">/ {pageCount}</span>
            </div>
            <button
              type="button"
              disabled={pageIndex >= pageCount - 1 || loading}
              onClick={() => onChangePage(pageIndex + 1)}
              className="w-7 h-7 grid place-items-center rounded-md text-slate-600 dark:text-slate-300 hover:bg-white dark:hover:bg-slate-700 disabled:opacity-35 transition cursor-pointer disabled:cursor-default"
              title="Trang tiếp"
            >
              <ChevronRight className="w-4 h-4" />
            </button>
          </div>
        )}

        {doc.kind !== "none" && (
          <div className="flex items-center gap-0.5 bg-slate-100 dark:bg-slate-800 rounded-lg p-0.5 border border-slate-200/80 dark:border-slate-700">
            <button
              type="button"
              onClick={onZoomOut}
              className="w-7 h-7 grid place-items-center rounded-md text-slate-600 dark:text-slate-300 hover:bg-white dark:hover:bg-slate-700 transition cursor-pointer"
              title="Thu nhỏ"
            >
              <ZoomOut className="w-3.5 h-3.5" />
            </button>
            <span className="px-2 text-xs font-mono tabular-nums font-medium text-slate-700 dark:text-slate-200 min-w-[52px] text-center">
              {Math.round(zoom * 100)}%
            </span>
            <button
              type="button"
              onClick={onZoomIn}
              className="w-7 h-7 grid place-items-center rounded-md text-slate-600 dark:text-slate-300 hover:bg-white dark:hover:bg-slate-700 transition cursor-pointer"
              title="Phóng to"
            >
              <ZoomIn className="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              onClick={onFitView}
              className="w-7 h-7 grid place-items-center rounded-md text-slate-600 dark:text-slate-300 hover:bg-white dark:hover:bg-slate-700 transition cursor-pointer"
              title="Vừa khung nhìn"
            >
              <Maximize2 className="w-3.5 h-3.5" />
            </button>
          </div>
        )}
      </div>

      {/* Right: Region Tool + Theme Toggle */}
      <div className="flex items-center gap-2">
        {isPdf && (
          <button
            type="button"
            onClick={onToggleRegion}
            className={`inline-flex items-center gap-1.5 h-8 px-3 rounded-lg text-xs font-semibold transition cursor-pointer border ${
              drawingRegion
                ? "bg-emerald-500 text-white border-emerald-600 shadow-xs"
                : "bg-white dark:bg-slate-800 text-slate-700 dark:text-slate-200 border-slate-200 dark:border-slate-700 hover:bg-slate-50 dark:hover:bg-slate-700"
            }`}
            title="Chấm đa giác khoanh vùng trên bản vẽ"
          >
            <Pentagon className="w-3.5 h-3.5" />
            {drawingRegion ? "Đang vẽ vùng…" : "Khoanh vùng"}
          </button>
        )}

        <button
          type="button"
          onClick={onToggleTheme}
          className="w-8 h-8 grid place-items-center rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-800 text-slate-600 dark:text-slate-300 hover:bg-slate-50 dark:hover:bg-slate-700 transition cursor-pointer"
          title={dark ? "Chuyển nền sáng" : "Chuyển nền tối"}
        >
          {dark ? <Sun className="w-4 h-4 text-amber-400" /> : <Moon className="w-4 h-4" />}
        </button>
      </div>
    </header>
  );
}
