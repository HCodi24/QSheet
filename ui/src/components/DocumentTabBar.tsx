import { useRef } from "react";
import { Compass, FileText, Plus, X } from "lucide-react";
import type { DocumentTab } from "../hooks/document-tabs";
import { QSheetSpinner } from "./QSheetLoader";

interface DocumentTabBarProps {
  tabs: DocumentTab[];
  activeTabId: string | null;
  dirtyTabIds: ReadonlySet<string>;
  onSelectTab: (id: string) => void;
  onCloseTab: (id: string) => void;
  onAddDrawing: () => void;
}

const FOCUS_RING =
  "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50";

export function DocumentTabBar({
  tabs,
  activeTabId,
  dirtyTabIds,
  onSelectTab,
  onCloseTab,
  onAddDrawing,
}: DocumentTabBarProps) {
  const scrollerRef = useRef<HTMLDivElement>(null);

  if (tabs.length === 0) return null;

  return (
    <div
      role="tablist"
      aria-label="Các bản vẽ đang mở"
      className="h-8 shrink-0 flex items-center px-1.5 bg-slate-100/90 dark:bg-slate-950 border-b border-slate-900/[0.08] dark:border-white/[0.08] select-none min-w-0"
    >
      {/* Horizontally scrollable tab strip */}
      <div
        ref={scrollerRef}
        onWheel={(e) => {
          const el = scrollerRef.current;
          if (!el || el.scrollWidth <= el.clientWidth) return;
          if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) {
            e.preventDefault();
            el.scrollLeft += e.deltaY;
          }
        }}
        className="flex-1 min-w-0 flex items-center gap-1 overflow-x-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
      >
        {tabs.map((item) => {
          const active = item.id === activeTabId;
          const isPdf = item.kind === "pdf";
          const dirty = dirtyTabIds.has(item.id);

          return (
            <div
              key={item.id}
              role="tab"
              aria-selected={active}
              tabIndex={active ? 0 : -1}
              title={dirty ? `${item.path} · Chưa lưu lớp tô` : item.path}
              onClick={() => onSelectTab(item.id)}
              onAuxClick={(e) => {
                if (e.button === 1) {
                  e.preventDefault();
                  onCloseTab(item.id);
                }
              }}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  onSelectTab(item.id);
                }
              }}
              className={`group relative h-6 flex items-center gap-1.5 pl-2 pr-1 min-w-[116px] max-w-[220px] shrink-0 rounded-md border cursor-pointer transition-colors duration-150 ${FOCUS_RING} ${
                active
                  ? "bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 font-medium border-slate-900/[0.08] dark:border-white/[0.10] shadow-[0_1px_2px_rgba(15,23,42,0.05)] dark:shadow-none"
                  : "bg-transparent border-transparent text-slate-600 dark:text-slate-400 hover:bg-white/65 hover:text-slate-900 dark:hover:bg-slate-900/60 dark:hover:text-slate-200"
              }`}
            >
              {item.loading ? (
                <QSheetSpinner className="w-3.5 h-3.5 shrink-0" />
              ) : isPdf ? (
                <FileText
                  className={`w-3.5 h-3.5 shrink-0 ${
                    active
                      ? "text-[#1E3A8A] dark:text-[#60a5fa]"
                      : "text-slate-400 dark:text-slate-500"
                  }`}
                  strokeWidth={1.5}
                />
              ) : (
                <Compass
                  className={`w-3.5 h-3.5 shrink-0 ${
                    active
                      ? "text-emerald-600 dark:text-emerald-400"
                      : "text-slate-400 dark:text-slate-500"
                  }`}
                  strokeWidth={1.5}
                />
              )}

              <span className="flex-1 min-w-0 truncate text-xs leading-none">
                {item.name}
                {dirty && <span className="sr-only"> (chưa lưu lớp tô)</span>}
              </span>
              {dirty && <span aria-hidden="true" className="size-1.5 shrink-0 rounded-full bg-amber-500" />}

              {isPdf && item.doc.kind === "pdf" && item.doc.info.pageCount > 1 && (
                <span className="text-[10px] font-mono tabular-nums text-slate-400 dark:text-slate-500 shrink-0">
                  {item.pageIndex + 1}/{item.doc.info.pageCount}
                </span>
              )}

              <button
                type="button"
                aria-label={`Đóng ${item.name}`}
                title="Đóng tab"
                onClick={(e) => {
                  e.stopPropagation();
                  onCloseTab(item.id);
                }}
                className={`w-4 h-4 grid place-items-center rounded shrink-0 text-slate-400 hover:text-slate-900 hover:bg-slate-200/80 dark:text-slate-500 dark:hover:text-slate-100 dark:hover:bg-slate-700/80 transition-opacity duration-150 cursor-pointer ${FOCUS_RING} ${
                  active
                    ? "opacity-75 hover:opacity-100"
                    : "opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
                }`}
              >
                <X className="w-3 h-3" strokeWidth={1.75} />
              </button>
            </div>
          );
        })}

        {/* Quick-add drawing button right after last tab */}
        <button
          type="button"
          onClick={onAddDrawing}
          title="Mở thêm bản vẽ (PDF hoặc DWG)"
          aria-label="Mở thêm bản vẽ"
          className={`w-6 h-6 grid place-items-center rounded-md shrink-0 text-slate-500 dark:text-slate-400 hover:bg-white/80 hover:text-slate-900 dark:hover:bg-slate-800 dark:hover:text-slate-100 transition-colors duration-150 cursor-pointer ${FOCUS_RING}`}
        >
          <Plus className="w-3.5 h-3.5" strokeWidth={1.75} />
        </button>
      </div>
    </div>
  );
}
