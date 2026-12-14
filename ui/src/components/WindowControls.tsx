import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauriRuntime } from "../api";

function MinimizeIcon() {
  return (
    <svg width="8" height="8" viewBox="0 0 12 12" aria-hidden="true">
      <rect x="2" y="5" width="8" height="2" rx="1" fill="currentColor" />
    </svg>
  );
}

function MaximizeIcon() {
  return (
    <svg width="8" height="8" viewBox="0 0 12 12" aria-hidden="true">
      <path
        d="M 2.2 3.3 Q 2.2 2.2 3.3 2.2 L 6.8 2.2 Q 7.8 2.2 7.1 2.9 L 2.9 7.1 Q 2.2 7.8 2.2 6.8 Z"
        fill="currentColor"
      />
      <path
        d="M 9.8 8.7 Q 9.8 9.8 8.7 9.8 L 5.2 9.8 Q 4.2 9.8 4.9 9.1 L 9.1 4.9 Q 9.8 4.2 9.8 5.2 Z"
        fill="currentColor"
      />
    </svg>
  );
}

function CloseIcon() {
  return (
    <svg width="8" height="8" viewBox="0 0 12 12" fill="none" aria-hidden="true">
      <path
        d="M 3.1 3.1 L 8.9 8.9 M 8.9 3.1 L 3.1 8.9"
        stroke="currentColor"
        strokeWidth="2.1"
        strokeLinecap="round"
      />
    </svg>
  );
}

const DOT_CLASS =
  "w-3 h-3 rounded-full grid place-items-center p-0 border-0 text-black/60 cursor-pointer transition-transform duration-150 ease-[cubic-bezier(0.22,1,0.36,1)] active:scale-95 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50";

const ICON_WRAP_CLASS =
  "opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 transition-opacity duration-150 ease-[cubic-bezier(0.22,1,0.36,1)]";

/** Minimize / maximize / close controls integrated into the custom title bar (desktop only). */
export function WindowControls() {
  if (!isTauriRuntime()) return null;

  const appWindow = getCurrentWindow();

  return (
    <div className="group flex items-center gap-2">
      <button
        type="button"
        aria-label="Thu nhỏ"
        title="Thu nhỏ"
        onClick={() => void appWindow.minimize()}
        className={`${DOT_CLASS} bg-[#febc2e]`}
      >
        <span className={ICON_WRAP_CLASS}>
          <MinimizeIcon />
        </span>
      </button>
      <button
        type="button"
        aria-label="Phóng to / Khôi phục"
        title="Phóng to / Khôi phục"
        onClick={() => void appWindow.toggleMaximize()}
        className={`${DOT_CLASS} bg-[#28c840]`}
      >
        <span className={ICON_WRAP_CLASS}>
          <MaximizeIcon />
        </span>
      </button>
      <button
        type="button"
        aria-label="Đóng"
        title="Đóng"
        onClick={() => void appWindow.close()}
        className={`${DOT_CLASS} bg-[#ff5f57]`}
      >
        <span className={ICON_WRAP_CLASS}>
          <CloseIcon />
        </span>
      </button>
    </div>
  );
}
