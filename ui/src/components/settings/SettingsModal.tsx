import { useEffect } from "react";
import { Info, Keyboard, Palette, SlidersHorizontal, X } from "lucide-react";
import type { UpdateUiState } from "../../update";
import { AboutSection } from "./AboutSection";
import { AppearanceSection } from "./AppearanceSection";
import { DrawingSection } from "./DrawingSection";
import { ShortcutsSection } from "./ShortcutsSection";
import {
  FOCUS_RING,
  MOTION_COLORS,
  type SettingsSection,
} from "./shared";

export type { SettingsSection };

interface SettingsModalProps {
  open: boolean;
  section: SettingsSection;
  dark: boolean;
  isNative: boolean;
  pdfLongSide: number;
  dwgFull: boolean;
  onChangeDwgFull: (full: boolean) => void;
  autocadColours: boolean;
  onChangeAutocadColours: (on: boolean) => void;
  appVersion: string;
  updateState: UpdateUiState;
  onClose: () => void;
  onChangeSection: (section: SettingsSection) => void;
  onChangeDark: (dark: boolean) => void;
  onChangePdfLongSide: (longSide: number) => void;
  onCheckUpdate: () => void;
  onInstallUpdate: () => void;
}

const NAV_ITEMS: Array<{
  id: SettingsSection;
  label: string;
  icon: typeof Palette;
}> = [
  { id: "appearance", label: "Giao diện", icon: Palette },
  { id: "drawing", label: "Bản vẽ & PDF", icon: SlidersHorizontal },
  { id: "shortcuts", label: "Phím tắt", icon: Keyboard },
  { id: "about", label: "Thông tin", icon: Info },
];

export function SettingsModal({
  open,
  section,
  dark,
  isNative,
  pdfLongSide,
  dwgFull,
  onChangeDwgFull,
  autocadColours,
  onChangeAutocadColours,
  appVersion,
  updateState,
  onClose,
  onChangeSection,
  onChangeDark,
  onChangePdfLongSide,
  onCheckUpdate,
  onInstallUpdate,
}: SettingsModalProps) {
  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="qsheet-settings-title"
      className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/35 dark:bg-slate-950/60"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="animate-menu-enter w-full max-w-[880px] h-[min(580px,84vh)] rounded-2xl bg-white dark:bg-slate-900 border border-slate-900/[0.08] dark:border-white/[0.08] shadow-[0_20px_50px_rgba(0,0,0,0.16)] dark:shadow-none flex flex-col overflow-hidden">
        {/* Top Header */}
        <div className="h-12 shrink-0 px-5 flex items-center justify-between border-b border-slate-900/[0.08] dark:border-white/[0.08] select-none">
          <h2
            id="qsheet-settings-title"
            className="text-sm font-semibold text-slate-900 dark:text-slate-100"
          >
            Cài đặt
          </h2>
          <button
            type="button"
            onClick={onClose}
            aria-label="Đóng cài đặt"
            className={`w-7 h-7 grid place-items-center rounded-md text-slate-500 dark:text-slate-400 hover:bg-slate-100 hover:text-slate-900 dark:hover:bg-slate-800 dark:hover:text-slate-100 cursor-pointer ${MOTION_COLORS} ${FOCUS_RING}`}
          >
            <X className="w-4 h-4" strokeWidth={1.5} />
          </button>
        </div>

        {/* Split Layout: Left Navigation + Right Content */}
        <div className="flex-1 flex min-h-0">
          {/* Left Navigation Sidebar */}
          <nav
            aria-label="Danh mục cài đặt"
            className="w-[204px] shrink-0 border-r border-slate-900/[0.08] dark:border-white/[0.08] p-3 flex flex-col gap-1 overflow-y-auto select-none"
          >
            {NAV_ITEMS.map(({ id, label, icon: Icon }) => {
              const active = section === id;
              return (
                <button
                  key={id}
                  type="button"
                  onClick={() => onChangeSection(id)}
                  aria-current={active ? "page" : undefined}
                  className={`w-full h-9 px-3 rounded-lg flex items-center gap-2.5 text-[13px] cursor-pointer text-left ${MOTION_COLORS} ${FOCUS_RING} ${
                    active
                      ? "bg-slate-100 dark:bg-slate-800 text-slate-900 dark:text-slate-100 font-medium"
                      : "text-slate-600 dark:text-slate-400 hover:bg-slate-100/70 hover:text-slate-900 dark:hover:bg-slate-800/50 dark:hover:text-slate-100 font-normal"
                  }`}
                >
                  <Icon
                    className={`w-4 h-4 shrink-0 ${
                      active
                        ? "text-slate-900 dark:text-slate-100"
                        : "text-slate-500 dark:text-slate-400"
                    }`}
                    strokeWidth={1.5}
                  />
                  <span className="truncate">{label}</span>
                </button>
              );
            })}
          </nav>

          {/* Right Content Pane */}
          <div className="flex-1 min-w-0 overflow-y-auto px-7 py-6">
            {section === "appearance" && (
              <AppearanceSection dark={dark} onChangeDark={onChangeDark} />
            )}
            {section === "drawing" && (
              <DrawingSection
                pdfLongSide={pdfLongSide}
                onChangePdfLongSide={onChangePdfLongSide}
                dwgFull={dwgFull}
                onChangeDwgFull={onChangeDwgFull}
                autocadColours={autocadColours}
                onChangeAutocadColours={onChangeAutocadColours}
              />
            )}
            {section === "shortcuts" && <ShortcutsSection />}
            {section === "about" && (
              <AboutSection
                isNative={isNative}
                appVersion={appVersion}
                updateState={updateState}
                onCheckUpdate={onCheckUpdate}
                onInstallUpdate={onInstallUpdate}
              />
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
