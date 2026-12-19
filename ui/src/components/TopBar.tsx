import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import {
  ChevronLeft,
  ChevronRight,
  Compass,
  FileText,
  Maximize2,
  Pentagon,
  Redo2,
  Save,
  Undo2,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import type { ActiveDoc } from "../types";
import { WindowControls } from "./WindowControls";

interface TopBarProps {
  doc: ActiveDoc;
  pageIndex: number;
  zoom: number;
  drawingRegion: boolean;
  isNative: boolean;
  loading: boolean;
  onOpenPdf: () => void;
  onOpenDwg: () => void;
  onChangePage: (index: number) => void;
  onZoomIn: () => void;
  onZoomOut: () => void;
  onFitView: () => void;
  onToggleRegion: () => void;
  onSave: () => void;
  canUndo: boolean;
  canRedo: boolean;
  onUndo: () => void;
  onRedo: () => void;
}

const FOCUS_RING =
  "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50";

const MOTION_COLORS = "transition-colors duration-150 ease-[cubic-bezier(0.22,1,0.36,1)]";

const TRACK_ICON_BTN = `w-6 h-6 grid place-items-center rounded text-slate-600 dark:text-slate-300 hover:bg-white hover:text-slate-900 dark:hover:bg-slate-700/80 dark:hover:text-slate-100 disabled:opacity-35 cursor-pointer disabled:cursor-default ${MOTION_COLORS} ${FOCUS_RING}`;

function HistoryButton({ label, shortcut, disabled, onClick, children }: {
  label: string;
  shortcut: string;
  disabled: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  const shortcutId = useId();

  return (
    <div className="group relative">
      <button
        type="button"
        className={TRACK_ICON_BTN}
        disabled={disabled}
        onClick={onClick}
        aria-label={label}
        aria-describedby={shortcutId}
      >
        {children}
      </button>
      <div
        role="tooltip"
        className="pointer-events-none absolute left-1/2 top-full mt-2 z-50 flex -translate-x-1/2 items-center gap-2 whitespace-nowrap rounded-md border border-slate-900/10 bg-slate-900 px-2 py-1 text-xs font-medium text-slate-50 opacity-0 shadow-sm transition-opacity duration-150 ease-[cubic-bezier(0.22,1,0.36,1)] group-hover:opacity-100 group-focus-within:opacity-100 motion-reduce:transition-none dark:border-white/10 dark:bg-slate-800 dark:text-slate-100"
      >
        <span aria-hidden="true">{label}</span>
        <kbd id={shortcutId} className="rounded border border-white/15 bg-white/10 px-1 py-0.5 font-mono text-[10px] leading-none text-slate-200">
          {shortcut}
        </kbd>
      </div>
    </div>
  );
}

export function TopBar({
  doc,
  pageIndex,
  zoom,
  drawingRegion,
  isNative,
  loading,
  onOpenPdf,
  onOpenDwg,
  onChangePage,
  onZoomIn,
  onZoomOut,
  onFitView,
  onToggleRegion,
  onSave,
  canUndo,
  canRedo,
  onUndo,
  onRedo,
}: TopBarProps) {
  const [fileMenuOpen, setFileMenuOpen] = useState(false);
  const [pageDraft, setPageDraft] = useState(String(pageIndex + 1));
  const fileMenuRef = useRef<HTMLDivElement>(null);
  const docPath = doc.kind === "pdf" ? doc.info.path : null;

  useEffect(() => {
    setPageDraft(String(pageIndex + 1));
  }, [pageIndex, docPath]);

  function commitPage() {
    const n = Number.parseInt(pageDraft, 10);
    if (Number.isFinite(n) && n >= 1 && n <= pageCount) {
      if (n - 1 !== pageIndex) onChangePage(n - 1);
    } else {
      setPageDraft(String(pageIndex + 1));
    }
  }

  useEffect(() => {
    if (!fileMenuOpen) return;
    const onPointerDown = (e: MouseEvent) => {
      if (!fileMenuRef.current?.contains(e.target as Node)) {
        setFileMenuOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setFileMenuOpen(false);
    };
    document.addEventListener("mousedown", onPointerDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [fileMenuOpen]);

  const isPdf = doc.kind === "pdf";
  const pageCount = isPdf ? doc.info.pageCount : 0;
  const activeName =
    doc.kind === "pdf"
      ? doc.info.name
      : doc.kind === "dwg"
      ? doc.data.name
      : null;

  return (
    <header className="relative h-10 shrink-0 flex items-center justify-between gap-3 px-3 bg-white dark:bg-slate-900 select-none z-40">
      {/* Frameless window drag & double-click maximize layer */}
      {isNative && (
        <div
          className="absolute inset-0 z-0"
          data-tauri-drag-region
        />
      )}

      {/* Left: Brand, File menu, Active document */}
      <div className="relative z-10 flex-1 min-w-0 flex items-center gap-2 pointer-events-none">
        <div className="flex items-center gap-2 pr-3 border-r border-slate-900/[0.08] dark:border-white/[0.08] shrink-0">
          <img
            src="/qsheet-icon.svg"
            alt="QSheet"
            className="w-5 h-5 rounded shrink-0"
          />
          <span className="text-sm font-semibold leading-none text-slate-900 dark:text-slate-100">
            QSheet
          </span>
        </div>

        <div ref={fileMenuRef} className="relative pointer-events-auto shrink-0">
          <button
            type="button"
            aria-haspopup="menu"
            aria-expanded={fileMenuOpen}
            onClick={() => setFileMenuOpen((v) => !v)}
            className={`inline-flex items-center h-7 px-2 rounded-md text-[13px] font-medium cursor-pointer ${MOTION_COLORS} ${FOCUS_RING} ${
              fileMenuOpen
                ? "bg-slate-100 dark:bg-slate-800 text-slate-900 dark:text-slate-100"
                : "text-slate-600 dark:text-slate-300 hover:bg-slate-100 hover:text-slate-900 dark:hover:bg-slate-800 dark:hover:text-slate-100"
            }`}
          >
            File
          </button>

          {fileMenuOpen && (
            <div
              role="menu"
              className="animate-menu-enter absolute left-0 top-full mt-1 w-48 p-1 rounded-lg bg-white dark:bg-slate-900 border border-slate-900/[0.08] dark:border-white/[0.08] shadow-[0_8px_24px_rgba(0,0,0,0.06)] dark:shadow-none z-50"
            >
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  setFileMenuOpen(false);
                  onOpenPdf();
                }}
                className={`w-full h-8 flex items-center gap-2 px-2 rounded text-[13px] font-normal text-slate-700 dark:text-slate-200 hover:bg-slate-100 hover:text-slate-900 dark:hover:bg-slate-800 dark:hover:text-slate-100 cursor-pointer text-left ${MOTION_COLORS} ${FOCUS_RING}`}
              >
                <FileText className="w-4 h-4 text-slate-500 dark:text-slate-400 shrink-0" strokeWidth={1.5} />
                Mở PDF
              </button>
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  setFileMenuOpen(false);
                  onOpenDwg();
                }}
                className={`w-full h-8 flex items-center gap-2 px-2 rounded text-[13px] font-normal text-slate-700 dark:text-slate-200 hover:bg-slate-100 hover:text-slate-900 dark:hover:bg-slate-800 dark:hover:text-slate-100 cursor-pointer text-left ${MOTION_COLORS} ${FOCUS_RING}`}
              >
                <Compass className="w-4 h-4 text-slate-500 dark:text-slate-400 shrink-0" strokeWidth={1.5} />
                Mở DWG
              </button>
              <button
                type="button"
                role="menuitem"
                disabled={doc.kind === "none"}
                onClick={() => {
                  setFileMenuOpen(false);
                  onSave();
                }}
                className={`w-full h-8 flex items-center gap-2 px-2 rounded text-[13px] font-normal text-slate-700 dark:text-slate-200 hover:bg-slate-100 hover:text-slate-900 dark:hover:bg-slate-800 dark:hover:text-slate-100 cursor-pointer disabled:opacity-40 disabled:cursor-default text-left ${MOTION_COLORS} ${FOCUS_RING}`}
              >
                <Save className="w-4 h-4 text-slate-500 dark:text-slate-400 shrink-0" strokeWidth={1.5} />
                Lưu
                <span className="ml-auto text-[11px] font-mono text-slate-400 dark:text-slate-500">Ctrl+S</span>
              </button>
            </div>
          )}
        </div>

        {doc.kind !== "none" && (
          <button
            type="button"
            onClick={onSave}
            className={`pointer-events-auto shrink-0 ${TRACK_ICON_BTN}`}
            aria-label="Lưu"
            title="Lưu (Ctrl+S) · Lưu thành (Ctrl+Shift+S)"
          >
            <Save className="w-4 h-4" strokeWidth={1.5} />
          </button>
        )}

        <div role="group" aria-label="Lịch sử thao tác" className="pointer-events-auto flex shrink-0 items-center gap-1">
          <HistoryButton label="Hoàn tác" shortcut="Ctrl+Z" disabled={!canUndo} onClick={onUndo}>
            <Undo2 aria-hidden="true" className="w-4 h-4" strokeWidth={1.5} />
          </HistoryButton>
          <HistoryButton label="Làm lại" shortcut="Ctrl+Y" disabled={!canRedo} onClick={onRedo}>
            <Redo2 aria-hidden="true" className="w-4 h-4" strokeWidth={1.5} />
          </HistoryButton>
        </div>

        {activeName && (
          <div
            title={activeName}
            className="pointer-events-auto hidden lg:flex items-center gap-2 h-7 px-2 rounded-md text-slate-600 dark:text-slate-300 max-w-[240px] min-w-0"
          >
            {isPdf ? (
              <FileText className="w-4 h-4 text-slate-400 dark:text-slate-500 shrink-0" strokeWidth={1.5} />
            ) : (
              <Compass className="w-4 h-4 text-slate-400 dark:text-slate-500 shrink-0" strokeWidth={1.5} />
            )}
            <span className="text-xs font-normal truncate">
              {activeName}
            </span>
          </div>
        )}
      </div>

      {/* Center: Page Navigation & Zoom instrumentation */}
      <div className="relative z-10 shrink-0 flex items-center gap-2">
        {isPdf && (
          <div className="h-7 flex items-center gap-0.5 p-0.5 rounded-md bg-slate-100/80 dark:bg-slate-800/80 ring-1 ring-inset ring-slate-900/[0.07] dark:ring-white/[0.08]">
            <button
              type="button"
              disabled={pageIndex <= 0 || loading}
              onClick={() => onChangePage(pageIndex - 1)}
              className={TRACK_ICON_BTN}
              aria-label="Trang trước"
              title="Trang trước"
            >
              <ChevronLeft className="w-4 h-4" strokeWidth={1.5} />
            </button>
            <div className="flex items-center gap-1 px-1 text-xs font-mono tabular-nums text-slate-600 dark:text-slate-300">
              <input
                type="text"
                inputMode="numeric"
                pattern="[0-9]*"
                value={pageDraft}
                aria-label="Số trang hiện tại"
                onChange={(e) => {
                  const digits = e.target.value.replace(/\D/g, "");
                  setPageDraft(digits);
                }}
                onBlur={commitPage}
                onKeyDown={(e) => {
                  if (e.key === "Enter") e.currentTarget.blur();
                }}
                className={`w-9 h-5 text-center bg-white dark:bg-slate-900 ring-1 ring-inset ring-slate-900/[0.08] dark:ring-white/[0.1] rounded text-xs font-medium text-slate-900 dark:text-slate-100 ${FOCUS_RING}`}
              />
              <span className="text-slate-400 dark:text-slate-500">/ {pageCount}</span>
            </div>
            <button
              type="button"
              disabled={pageIndex >= pageCount - 1 || loading}
              onClick={() => onChangePage(pageIndex + 1)}
              className={TRACK_ICON_BTN}
              aria-label="Trang sau"
              title="Trang sau"
            >
              <ChevronRight className="w-4 h-4" strokeWidth={1.5} />
            </button>
          </div>
        )}

        {doc.kind !== "none" && (
          <div className="h-7 flex items-center gap-0.5 p-0.5 rounded-md bg-slate-100/80 dark:bg-slate-800/80 ring-1 ring-inset ring-slate-900/[0.07] dark:ring-white/[0.08]">
            <button
              type="button"
              onClick={onZoomOut}
              className={TRACK_ICON_BTN}
              aria-label="Thu nhỏ"
              title="Thu nhỏ"
            >
              <ZoomOut className="w-4 h-4" strokeWidth={1.5} />
            </button>
            <span className="min-w-12 px-1.5 whitespace-nowrap text-center text-xs font-mono tabular-nums font-medium text-slate-700 dark:text-slate-200">
              {zoom * 100 >= 1
                ? `${Math.round(zoom * 100)}%`
                : `${(zoom * 100).toFixed(1)}%`}
            </span>
            <button
              type="button"
              onClick={onZoomIn}
              className={TRACK_ICON_BTN}
              aria-label="Phóng to"
              title="Phóng to"
            >
              <ZoomIn className="w-4 h-4" strokeWidth={1.5} />
            </button>
            <button
              type="button"
              onClick={onFitView}
              className={TRACK_ICON_BTN}
              aria-label="Vừa khung"
              title="Vừa khung"
            >
              <Maximize2 className="w-4 h-4" strokeWidth={1.5} />
            </button>
          </div>
        )}
      </div>

      {/* Right: Region Tool & Window Controls */}
      <div className="relative z-10 flex-1 flex items-center justify-end gap-2">
        {isPdf && (
          <button
            type="button"
            onClick={onToggleRegion}
            className={`inline-flex items-center gap-2 h-7 px-2.5 rounded-md text-xs font-medium cursor-pointer ${MOTION_COLORS} ${FOCUS_RING} ${
              drawingRegion
                ? "bg-[#1E3A8A] text-white dark:bg-[#2563eb] dark:text-white"
                : "text-slate-600 dark:text-slate-300 bg-slate-100/80 dark:bg-slate-800/80 ring-1 ring-inset ring-slate-900/[0.07] dark:ring-white/[0.08] hover:bg-slate-200/70 hover:text-slate-900 dark:hover:bg-slate-700/80 dark:hover:text-slate-100"
            }`}
            title="Chấm đa giác khoanh vùng trên bản vẽ"
          >
            <Pentagon className="w-4 h-4 shrink-0" strokeWidth={1.5} />
            {drawingRegion ? "Đang vẽ vùng" : "Khoanh vùng"}
          </button>
        )}

        {isNative && (
          <div
            className={`flex items-center ${
              isPdf
                ? "pl-3 ml-1 h-4 border-l border-slate-900/[0.08] dark:border-white/[0.08]"
                : ""
            }`}
          >
            <WindowControls />
          </div>
        )}
      </div>
    </header>
  );
}
