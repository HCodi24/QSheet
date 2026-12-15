import type { ReactNode } from "react";
import {
  FileSpreadsheet,
  GripVertical,
  Layers,
  LayoutGrid,
  Paintbrush,
  PanelLeftClose,
  PanelLeftOpen,
  PanelRightClose,
  PanelRightOpen,
  Ruler,
} from "lucide-react";
import {
  MAX_INSPECTOR_WIDTH,
  MIN_INSPECTOR_WIDTH,
  type InspectorDockDrag,
  type InspectorSide,
} from "../hooks/useInspectorLayout";
import type { SidebarTab } from "./LeftSidebar";

const TAB_META: Record<
  SidebarTab,
  { label: string; icon: typeof LayoutGrid }
> = {
  beam: { label: "Thép dầm", icon: LayoutGrid },
  wall: { label: "Tường & Cửa", icon: Ruler },
  dwg: { label: "Layer DWG", icon: Layers },
  paint: { label: "Tô màu", icon: Paintbrush },
  excel: { label: "Xuất Excel", icon: FileSpreadsheet },
};

interface InspectorDockProps {
  tab: SidebarTab;
  side: InspectorSide;
  width: number;
  collapsed: boolean;
  hasDocTabs?: boolean;
  resizing: boolean;
  dockDrag: InspectorDockDrag | null;
  dwgLayerCount?: number | null;
  onCollapse: () => void;
  onExpand: () => void;
  onStartResize: (e: React.PointerEvent<HTMLDivElement>) => void;
  onResetWidth: () => void;
  onNudgeWidth: (delta: number) => void;
  onStartDockDrag: (e: React.PointerEvent<HTMLDivElement>) => void;
  children: ReactNode;
}

export function InspectorDock({
  tab,
  side,
  width,
  collapsed,
  hasDocTabs = false,
  resizing,
  dockDrag,
  dwgLayerCount,
  onCollapse,
  onExpand,
  onStartResize,
  onResetWidth,
  onNudgeWidth,
  onStartDockDrag,
  children,
}: InspectorDockProps) {
  const { label, icon: TabIcon } = TAB_META[tab];

  return (
    <>
      {!collapsed && (
        <aside
          style={{ width: `${width}px` }}
          className={`relative shrink-0 flex flex-col bg-slate-50 dark:bg-slate-900 ${
            side === "right" ? "border-l" : "border-r"
          } border-slate-900/[0.08] dark:border-white/[0.08] min-h-0 transition-opacity duration-150 ${
            dockDrag && dockDrag.targetSide !== side ? "opacity-45" : ""
          }`}
        >
          {/* Vertical Resize Handle */}
          <div
            role="separator"
            aria-orientation="vertical"
            aria-label="Kéo để thay đổi độ rộng bảng công cụ"
            aria-valuenow={width}
            aria-valuemin={MIN_INSPECTOR_WIDTH}
            aria-valuemax={MAX_INSPECTOR_WIDTH}
            tabIndex={0}
            title="Kéo để chỉnh độ rộng · Nhấp đúp để đặt lại mặc định"
            onPointerDown={onStartResize}
            onDoubleClick={onResetWidth}
            onKeyDown={(e) => {
              const step = side === "right" ? 16 : -16;
              if (e.key === "ArrowLeft") {
                e.preventDefault();
                onNudgeWidth(step);
              } else if (e.key === "ArrowRight") {
                e.preventDefault();
                onNudgeWidth(-step);
              }
            }}
            className={`group absolute inset-y-0 ${
              side === "right" ? "-left-1" : "-right-1"
            } w-2 z-20 cursor-col-resize flex items-center justify-center focus-visible:outline-none`}
          >
            <span
              aria-hidden="true"
              className={`w-0.5 h-full transition-colors duration-150 ${
                resizing
                  ? "bg-[#1E3A8A] dark:bg-[#3b82f6]"
                  : "bg-transparent group-hover:bg-[#1E3A8A]/45 dark:group-hover:bg-[#3b82f6]/60 group-focus-visible:bg-[#1E3A8A]"
              }`}
            />
          </div>

          {/* Active Section Header (Drag to dock left/right) */}
          <div
            onPointerDown={onStartDockDrag}
            title="Kéo sang trái hoặc phải để đổi vị trí bảng công cụ"
            className="h-10 shrink-0 px-3 flex items-center justify-between gap-2 border-b border-slate-900/[0.08] dark:border-white/[0.08] bg-white dark:bg-slate-900 select-none cursor-grab active:cursor-grabbing"
          >
            <div className="flex items-center gap-1.5 min-w-0 text-[13px] font-semibold text-slate-900 dark:text-slate-100">
              <GripVertical
                className="w-3.5 h-3.5 text-slate-400 dark:text-slate-500 shrink-0"
                strokeWidth={1.5}
              />
              <TabIcon
                className="w-4 h-4 text-slate-500 dark:text-slate-400 shrink-0"
                strokeWidth={1.5}
              />
              <span className="truncate">{label}</span>
            </div>

            <div className="flex items-center gap-1.5 shrink-0">
              {tab === "dwg" && typeof dwgLayerCount === "number" && (
                <span className="text-xs font-mono tabular-nums text-slate-500 dark:text-slate-400">
                  {dwgLayerCount} lớp
                </span>
              )}
              <button
                type="button"
                onClick={onCollapse}
                title="Thu gọn bảng công cụ"
                aria-label="Thu gọn bảng công cụ"
                className="w-7 h-7 grid place-items-center rounded-md text-slate-500 dark:text-slate-400 hover:bg-slate-100 hover:text-slate-900 dark:hover:bg-slate-800 dark:hover:text-slate-100 transition-colors duration-150 cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50"
              >
                {side === "right" ? (
                  <PanelRightClose className="w-4 h-4" strokeWidth={1.5} />
                ) : (
                  <PanelLeftClose className="w-4 h-4" strokeWidth={1.5} />
                )}
              </button>
            </div>
          </div>

          {/* Tab Body */}
          <div className="flex-1 overflow-y-auto">{children}</div>
        </aside>
      )}

      {/* Compact Expand Button when Inspector is collapsed */}
      {collapsed && (
        <button
          type="button"
          onClick={onExpand}
          title="Mở bảng công cụ"
          aria-label="Mở bảng công cụ"
          className={`absolute ${hasDocTabs ? "top-10" : "top-2.5"} ${
            side === "right" ? "right-2.5" : "left-2.5"
          } z-20 h-8 px-2.5 rounded-lg inline-flex items-center gap-1.5 text-xs font-medium bg-white/95 dark:bg-slate-900/95 text-slate-700 dark:text-slate-200 hover:bg-white hover:text-slate-900 dark:hover:bg-slate-800 dark:hover:text-slate-50 border border-slate-900/[0.08] dark:border-white/[0.10] shadow-xs backdrop-blur transition-colors duration-150 cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50`}
        >
          {side === "right" ? (
            <PanelRightOpen
              className="w-4 h-4 text-slate-500 dark:text-slate-400 shrink-0"
              strokeWidth={1.5}
            />
          ) : (
            <PanelLeftOpen
              className="w-4 h-4 text-slate-500 dark:text-slate-400 shrink-0"
              strokeWidth={1.5}
            />
          )}
          <span>{label}</span>
        </button>
      )}

      {/* Live Drop-Zone Preview while dragging inspector to left/right */}
      {dockDrag && (
        <div
          aria-hidden="true"
          style={{ width: `${Math.min(width, 420)}px` }}
          className={`pointer-events-none absolute inset-y-2 ${
            dockDrag.targetSide === "left" ? "left-2" : "right-2"
          } z-30 rounded-xl border-2 border-dashed border-[#1E3A8A]/55 dark:border-[#3b82f6]/70 bg-[#1E3A8A]/[0.07] dark:bg-[#3b82f6]/[0.11] flex items-center justify-center transition-all duration-150 ease-[cubic-bezier(0.22,1,0.36,1)]`}
        >
          <span className="px-3 py-1.5 rounded-lg text-xs font-medium bg-white/95 dark:bg-slate-900/95 text-[#1E3A8A] dark:text-[#60a5fa] border border-slate-900/[0.08] dark:border-white/[0.10] shadow-xs">
            {dockDrag.targetSide === "left"
              ? "Thả để đặt bên trái"
              : "Thả để đặt bên phải"}
          </span>
        </div>
      )}
    </>
  );
}

interface InspectorDragPillProps {
  tab: SidebarTab;
  dockDrag: InspectorDockDrag | null;
}

export function InspectorDragPill({ tab, dockDrag }: InspectorDragPillProps) {
  if (!dockDrag) return null;
  const { label, icon: TabIcon } = TAB_META[tab];

  return (
    <div
      aria-hidden="true"
      style={{ left: `${dockDrag.x + 14}px`, top: `${dockDrag.y + 14}px` }}
      className="fixed z-50 pointer-events-none flex items-center gap-2 px-3 py-1.5 rounded-lg bg-white/95 dark:bg-slate-900/95 border border-slate-900/[0.10] dark:border-white/[0.12] shadow-md text-xs font-semibold text-slate-900 dark:text-slate-100"
    >
      <TabIcon
        className="w-3.5 h-3.5 text-[#1E3A8A] dark:text-[#60a5fa]"
        strokeWidth={1.5}
      />
      <span>{label}</span>
    </div>
  );
}
