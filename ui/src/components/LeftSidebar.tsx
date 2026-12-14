import {
  Download,
  Layers,
  LayoutGrid,
  Paintbrush,
  Ruler,
  Settings,
} from "lucide-react";
import { QSheetSpinner } from "./QSheetLoader";

export type SidebarTab = "beam" | "wall" | "dwg" | "paint";

interface LeftSidebarProps {
  activeTab: SidebarTab;
  inspectorOpen?: boolean;
  hasDwg: boolean;
  dwgLayerCount: number;
  settingsOpen: boolean;
  updateAvailableVersion?: string | null;
  updateBusy?: boolean;
  onSelectTab: (tab: SidebarTab) => void;
  onOpenSettings: () => void;
  onOpenUpdate: () => void;
}

const FOCUS_RING =
  "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50";

const MOTION_COLORS =
  "transition-colors duration-150 ease-[cubic-bezier(0.22,1,0.36,1)]";

export function LeftSidebar({
  activeTab,
  inspectorOpen = true,
  hasDwg,
  dwgLayerCount,
  settingsOpen,
  updateAvailableVersion,
  updateBusy = false,
  onSelectTab,
  onOpenSettings,
  onOpenUpdate,
}: LeftSidebarProps) {
  const items: Array<{
    id: SidebarTab;
    label: string;
    hint?: string;
    icon: typeof LayoutGrid;
  }> = [
    { id: "beam", label: "Thép dầm", icon: LayoutGrid },
    { id: "wall", label: "Tường & Cửa", icon: Ruler },
    {
      id: "dwg",
      label: "Layer DWG",
      hint: hasDwg ? `${dwgLayerCount}` : undefined,
      icon: Layers,
    },
    { id: "paint", label: "Tô màu", icon: Paintbrush },
  ];

  return (
    <nav
      aria-label="Phân hệ bóc tách"
      className="relative w-12 shrink-0 flex flex-col items-center justify-between py-2 bg-white dark:bg-slate-900 select-none z-30"
    >
      <div className="w-full flex flex-col items-center gap-1">
        {items.map(({ id, label, hint, icon: Icon }) => {
          const active = inspectorOpen && activeTab === id;
          return (
            <div
              key={id}
              className="group relative w-full flex items-center justify-center"
            >
              {active && (
                <span
                  aria-hidden="true"
                  className="absolute left-0 top-1/2 -translate-y-1/2 w-0.5 h-5 rounded-r bg-[#1E3A8A] dark:bg-[#3b82f6]"
                />
              )}

              <button
                type="button"
                onClick={() => onSelectTab(id)}
                aria-label={label}
                aria-current={active ? "page" : undefined}
                className={`w-8 h-8 grid place-items-center rounded-md cursor-pointer ${MOTION_COLORS} ${FOCUS_RING} ${
                  active
                    ? "bg-slate-100 dark:bg-slate-800 text-[#1E3A8A] dark:text-[#60a5fa]"
                    : "text-slate-500 dark:text-slate-400 hover:bg-slate-100 hover:text-slate-900 dark:hover:bg-slate-800 dark:hover:text-slate-100"
                }`}
              >
                <Icon className="w-4 h-4 shrink-0" strokeWidth={1.5} />
              </button>

              <span
                role="tooltip"
                className="pointer-events-none absolute left-full ml-2 px-2 py-1 rounded-md text-xs font-medium whitespace-nowrap bg-slate-900 text-slate-50 dark:bg-slate-800 dark:text-slate-100 border border-slate-900/10 dark:border-white/10 shadow-sm opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 transition-opacity duration-150 ease-[cubic-bezier(0.22,1,0.36,1)] z-30 flex items-center gap-1.5"
              >
                <span>{label}</span>
                {hint && (
                  <span className="font-mono tabular-nums text-[11px] text-slate-400 dark:text-slate-400">
                    {hint}
                  </span>
                )}
              </span>
            </div>
          );
        })}
      </div>

      {/* Bottom: Optional Update Notice + Settings */}
      <div className="w-full flex flex-col items-center gap-1">
        {updateAvailableVersion && (
          <div className="group relative w-full flex items-center justify-center">
            <button
              type="button"
              onClick={onOpenUpdate}
              aria-label={`Có bản cập nhật mới v${updateAvailableVersion}`}
              className={`relative w-8 h-8 grid place-items-center rounded-md cursor-pointer bg-[#1E3A8A]/[0.08] text-[#1E3A8A] hover:bg-[#1E3A8A]/[0.15] dark:bg-[#3b82f6]/[0.14] dark:text-[#60a5fa] dark:hover:bg-[#3b82f6]/[0.22] ${MOTION_COLORS} ${FOCUS_RING}`}
            >
              {updateBusy ? (
                <QSheetSpinner className="w-4 h-4 shrink-0" />
              ) : (
                <Download className="w-4 h-4 shrink-0" strokeWidth={1.5} />
              )}
              {!updateBusy && (
                <span
                  aria-hidden="true"
                  className="absolute top-1 right-1 w-1.5 h-1.5 rounded-full bg-emerald-500 ring-2 ring-white dark:ring-slate-900"
                />
              )}
            </button>

            <span
              role="tooltip"
              className="pointer-events-none absolute left-full ml-2 px-2 py-1 rounded-md text-xs font-medium whitespace-nowrap bg-slate-900 text-slate-50 dark:bg-slate-800 dark:text-slate-100 border border-slate-900/10 dark:border-white/10 shadow-sm opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 transition-opacity duration-150 ease-[cubic-bezier(0.22,1,0.36,1)] z-30 flex items-center gap-1.5"
            >
              <span>
                {updateBusy ? "Đang cập nhật" : "Cập nhật mới"}
              </span>
              <span className="font-mono tabular-nums text-[11px] text-emerald-400">
                v{updateAvailableVersion}
              </span>
            </span>
          </div>
        )}

        <div className="group relative w-full flex items-center justify-center">
          <button
            type="button"
            onClick={onOpenSettings}
            aria-label="Cài đặt"
            aria-expanded={settingsOpen}
            className={`w-8 h-8 grid place-items-center rounded-md cursor-pointer ${MOTION_COLORS} ${FOCUS_RING} ${
              settingsOpen
                ? "bg-slate-100 dark:bg-slate-800 text-[#1E3A8A] dark:text-[#60a5fa]"
                : "text-slate-500 dark:text-slate-400 hover:bg-slate-100 hover:text-slate-900 dark:hover:bg-slate-800 dark:hover:text-slate-100"
            }`}
          >
            <Settings className="w-4 h-4 shrink-0" strokeWidth={1.5} />
          </button>

          <span
            role="tooltip"
            className="pointer-events-none absolute left-full ml-2 px-2 py-1 rounded-md text-xs font-medium whitespace-nowrap bg-slate-900 text-slate-50 dark:bg-slate-800 dark:text-slate-100 border border-slate-900/10 dark:border-white/10 shadow-sm opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 transition-opacity duration-150 ease-[cubic-bezier(0.22,1,0.36,1)] z-30"
          >
            Cài đặt
          </span>
        </div>
      </div>
    </nav>
  );
}
