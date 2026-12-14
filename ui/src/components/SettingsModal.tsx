import { useEffect, useState } from "react";
import {
  Check,
  FileText,
  Info,
  Keyboard,
  Moon,
  Palette,
  SlidersHorizontal,
  Sun,
  X,
} from "lucide-react";

type SettingsSection = "appearance" | "drawing" | "shortcuts" | "about";

interface SettingsModalProps {
  open: boolean;
  dark: boolean;
  isNative: boolean;
  pdfLongSide: number;
  onClose: () => void;
  onChangeDark: (dark: boolean) => void;
  onChangePdfLongSide: (longSide: number) => void;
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

const PDF_QUALITY_OPTIONS = [
  {
    value: 1600,
    label: "1600 px",
    badge: "Nhanh",
    desc: "Tải nhanh, phù hợp khi duyệt nhiều trang bản vẽ",
  },
  {
    value: 2400,
    label: "2400 px",
    badge: "Chuẩn",
    desc: "Cân bằng giữa tốc độ dựng trang và độ rõ ký hiệu thép",
  },
  {
    value: 3200,
    label: "3200 px",
    badge: "Sắc nét",
    desc: "Chi tiết cao cho bản vẽ khổ lớn A1/A0 và chữ nhỏ",
  },
];

const SHORTCUTS = [
  {
    key: "Cuộn chuột",
    title: "Phóng to / thu nhỏ bản vẽ",
    desc: "Thu phóng không giới hạn theo vị trí con trỏ",
  },
  {
    key: "Kéo chuột",
    title: "Di chuyển vùng nhìn",
    desc: "Giữ chuột trái và kéo để trượt khung bản vẽ",
  },
  {
    key: "Chuột phải",
    title: "Bỏ điểm đa giác vừa chấm",
    desc: "Hoàn tác điểm gần nhất khi đang khoanh vùng",
  },
  {
    key: "Esc",
    title: "Huỷ thao tác hiện tại",
    desc: "Thoát chế độ khoanh vùng hoặc đóng bảng cài đặt",
  },
];

const FOCUS_RING =
  "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50";

const MOTION_COLORS =
  "transition-colors duration-150 ease-[cubic-bezier(0.22,1,0.36,1)]";

export function SettingsModal({
  open,
  dark,
  isNative,
  pdfLongSide,
  onClose,
  onChangeDark,
  onChangePdfLongSide,
}: SettingsModalProps) {
  const [section, setSection] = useState<SettingsSection>("appearance");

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
                  onClick={() => setSection(id)}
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
              <div>
                <h3 className="text-lg font-semibold tracking-tight text-slate-900 dark:text-slate-100">
                  Giao diện
                </h3>
                <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">
                  Chọn chế độ màu nền cho toàn bộ cửa sổ làm việc và khung bản vẽ.
                </p>

                <div className="mt-4 rounded-xl border border-slate-900/[0.08] dark:border-white/[0.08] bg-white dark:bg-slate-900 divide-y divide-slate-900/[0.06] dark:divide-white/[0.06] overflow-hidden">
                  {/* Light Mode Row */}
                  <div className="px-4 py-3 flex items-center justify-between gap-3">
                    <div className="flex items-center gap-3 min-w-0">
                      <div className="w-8 h-8 rounded-lg border border-slate-900/[0.08] dark:border-white/[0.08] bg-slate-50 dark:bg-slate-800/70 grid place-items-center text-slate-600 dark:text-slate-300 shrink-0">
                        <Sun className="w-4 h-4" strokeWidth={1.5} />
                      </div>
                      <div className="min-w-0">
                        <div className="text-[13px] font-medium text-slate-900 dark:text-slate-100">
                          Nền sáng
                        </div>
                        <div className="mt-0.5 flex items-center gap-1.5 text-xs text-slate-500 dark:text-slate-400">
                          <span
                            aria-hidden="true"
                            className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                              !dark
                                ? "bg-emerald-500"
                                : "bg-slate-300 dark:bg-slate-600"
                            }`}
                          />
                          <span className="truncate">
                            {!dark ? "Đang dùng" : "Bề mặt giấy sáng, dễ đọc ban ngày"}
                          </span>
                        </div>
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => onChangeDark(false)}
                      disabled={!dark}
                      className={`shrink-0 inline-flex items-center gap-1.5 h-8 px-3 rounded-lg text-xs font-medium ${MOTION_COLORS} ${FOCUS_RING} ${
                        !dark
                          ? "bg-slate-100 dark:bg-slate-800 text-slate-700 dark:text-slate-200 cursor-default"
                          : "border border-slate-900/[0.12] dark:border-white/[0.12] text-slate-700 dark:text-slate-200 hover:bg-slate-50 dark:hover:bg-slate-800 cursor-pointer"
                      }`}
                    >
                      {!dark && <Check className="w-3.5 h-3.5 text-emerald-600 dark:text-emerald-400" strokeWidth={1.75} />}
                      <span>{!dark ? "Đang chọn" : "Áp dụng"}</span>
                    </button>
                  </div>

                  {/* Dark Mode Row */}
                  <div className="px-4 py-3 flex items-center justify-between gap-3">
                    <div className="flex items-center gap-3 min-w-0">
                      <div className="w-8 h-8 rounded-lg border border-slate-900/[0.08] dark:border-white/[0.08] bg-slate-50 dark:bg-slate-800/70 grid place-items-center text-slate-600 dark:text-slate-300 shrink-0">
                        <Moon className="w-4 h-4" strokeWidth={1.5} />
                      </div>
                      <div className="min-w-0">
                        <div className="text-[13px] font-medium text-slate-900 dark:text-slate-100">
                          Nền tối
                        </div>
                        <div className="mt-0.5 flex items-center gap-1.5 text-xs text-slate-500 dark:text-slate-400">
                          <span
                            aria-hidden="true"
                            className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                              dark
                                ? "bg-emerald-500"
                                : "bg-slate-300 dark:bg-slate-600"
                            }`}
                          />
                          <span className="truncate">
                            {dark ? "Đang dùng" : "Giảm chói mắt khi làm việc lâu hoặc ban đêm"}
                          </span>
                        </div>
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => onChangeDark(true)}
                      disabled={dark}
                      className={`shrink-0 inline-flex items-center gap-1.5 h-8 px-3 rounded-lg text-xs font-medium ${MOTION_COLORS} ${FOCUS_RING} ${
                        dark
                          ? "bg-slate-100 dark:bg-slate-800 text-slate-700 dark:text-slate-200 cursor-default"
                          : "border border-slate-900/[0.12] dark:border-white/[0.12] text-slate-700 dark:text-slate-200 hover:bg-slate-50 dark:hover:bg-slate-800 cursor-pointer"
                      }`}
                    >
                      {dark && <Check className="w-3.5 h-3.5 text-emerald-600 dark:text-emerald-400" strokeWidth={1.75} />}
                      <span>{dark ? "Đang chọn" : "Áp dụng"}</span>
                    </button>
                  </div>
                </div>
              </div>
            )}

            {section === "drawing" && (
              <div>
                <div className="flex items-center justify-between gap-3">
                  <h3 className="text-lg font-semibold tracking-tight text-slate-900 dark:text-slate-100">
                    Bản vẽ &amp; PDF
                  </h3>
                  <span className="px-2 py-0.5 rounded-md bg-slate-100 dark:bg-slate-800 text-xs font-mono tabular-nums text-slate-600 dark:text-slate-300">
                    {pdfLongSide} px
                  </span>
                </div>
                <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">
                  Độ phân giải cạnh dài khi dựng trang PDF. Thay đổi sẽ dựng lại ngay trang đang mở.
                </p>

                <div className="mt-4 rounded-xl border border-slate-900/[0.08] dark:border-white/[0.08] bg-white dark:bg-slate-900 divide-y divide-slate-900/[0.06] dark:divide-white/[0.06] overflow-hidden">
                  {PDF_QUALITY_OPTIONS.map((opt) => {
                    const active = pdfLongSide === opt.value;
                    return (
                      <div
                        key={opt.value}
                        className="px-4 py-3 flex items-center justify-between gap-3"
                      >
                        <div className="flex items-center gap-3 min-w-0">
                          <div className="w-8 h-8 rounded-lg border border-slate-900/[0.08] dark:border-white/[0.08] bg-slate-50 dark:bg-slate-800/70 grid place-items-center text-slate-600 dark:text-slate-300 shrink-0">
                            <FileText className="w-4 h-4" strokeWidth={1.5} />
                          </div>
                          <div className="min-w-0">
                            <div className="flex items-center gap-2">
                              <span className="text-[13px] font-medium font-mono tabular-nums text-slate-900 dark:text-slate-100">
                                {opt.label}
                              </span>
                              <span className="px-1.5 py-0.5 rounded-md text-[11px] bg-slate-100 dark:bg-slate-800 text-slate-500 dark:text-slate-400">
                                {opt.badge}
                              </span>
                            </div>
                            <div className="mt-0.5 flex items-center gap-1.5 text-xs text-slate-500 dark:text-slate-400">
                              <span
                                aria-hidden="true"
                                className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                                  active
                                    ? "bg-emerald-500"
                                    : "bg-slate-300 dark:bg-slate-600"
                                }`}
                              />
                              <span className="truncate">{opt.desc}</span>
                            </div>
                          </div>
                        </div>

                        <button
                          type="button"
                          onClick={() => onChangePdfLongSide(opt.value)}
                          disabled={active}
                          className={`shrink-0 inline-flex items-center gap-1.5 h-8 px-3 rounded-lg text-xs font-medium ${MOTION_COLORS} ${FOCUS_RING} ${
                            active
                              ? "bg-slate-100 dark:bg-slate-800 text-slate-700 dark:text-slate-200 cursor-default"
                              : "border border-slate-900/[0.12] dark:border-white/[0.12] text-slate-700 dark:text-slate-200 hover:bg-slate-50 dark:hover:bg-slate-800 cursor-pointer"
                          }`}
                        >
                          {active && (
                            <Check
                              className="w-3.5 h-3.5 text-emerald-600 dark:text-emerald-400"
                              strokeWidth={1.75}
                            />
                          )}
                          <span>{active ? "Đang chọn" : "Chọn"}</span>
                        </button>
                      </div>
                    );
                  })}
                </div>
              </div>
            )}

            {section === "shortcuts" && (
              <div>
                <h3 className="text-lg font-semibold tracking-tight text-slate-900 dark:text-slate-100">
                  Phím tắt
                </h3>
                <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">
                  Các thao tác chuột và bàn phím hỗ trợ trên khung bản vẽ.
                </p>

                <div className="mt-4 rounded-xl border border-slate-900/[0.08] dark:border-white/[0.08] bg-white dark:bg-slate-900 divide-y divide-slate-900/[0.06] dark:divide-white/[0.06] overflow-hidden">
                  {SHORTCUTS.map((item) => (
                    <div
                      key={item.key}
                      className="px-4 py-3 flex items-center justify-between gap-3"
                    >
                      <div className="min-w-0">
                        <div className="text-[13px] font-medium text-slate-900 dark:text-slate-100">
                          {item.title}
                        </div>
                        <div className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
                          {item.desc}
                        </div>
                      </div>
                      <kbd className="shrink-0 px-2 py-1 rounded-md bg-slate-100 dark:bg-slate-800 border border-slate-900/[0.08] dark:border-white/[0.08] font-mono text-xs text-slate-700 dark:text-slate-200">
                        {item.key}
                      </kbd>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {section === "about" && (
              <div>
                <h3 className="text-lg font-semibold tracking-tight text-slate-900 dark:text-slate-100">
                  Thông tin
                </h3>
                <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">
                  Chi tiết phiên bản và định dạng bản vẽ được QSheet hỗ trợ.
                </p>

                <div className="mt-4 rounded-xl border border-slate-900/[0.08] dark:border-white/[0.08] bg-white dark:bg-slate-900 divide-y divide-slate-900/[0.06] dark:divide-white/[0.06] overflow-hidden">
                  <div className="px-4 py-3 flex items-center justify-between gap-3">
                    <div className="flex items-center gap-3 min-w-0">
                      <div className="w-8 h-8 rounded-lg border border-slate-900/[0.08] dark:border-white/[0.08] bg-slate-50 dark:bg-slate-800/70 grid place-items-center shrink-0">
                        <img
                          src="/qsheet-icon.svg"
                          alt="QSheet"
                          className="w-5 h-5 rounded"
                        />
                      </div>
                      <div className="min-w-0">
                        <div className="flex items-center gap-2">
                          <span className="text-[13px] font-medium text-slate-900 dark:text-slate-100">
                            QSheet
                          </span>
                          <span className="px-1.5 py-0.5 rounded-md text-[11px] font-mono tabular-nums bg-slate-100 dark:bg-slate-800 text-slate-500 dark:text-slate-400">
                            v0.1.0
                          </span>
                        </div>
                        <div className="mt-0.5 flex items-center gap-1.5 text-xs text-slate-500 dark:text-slate-400">
                          <span
                            aria-hidden="true"
                            className="w-1.5 h-1.5 rounded-full bg-emerald-500 shrink-0"
                          />
                          <span>
                            {isNative ? "Desktop (Tauri)" : "Web Preview"}
                          </span>
                        </div>
                      </div>
                    </div>
                  </div>

                  <div className="px-4 py-3 flex items-center justify-between gap-3">
                    <div>
                      <div className="text-[13px] font-medium text-slate-900 dark:text-slate-100">
                        Định dạng đầu vào
                      </div>
                      <div className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
                        Bản vẽ kết cấu, kiến trúc và mặt bằng CAD
                      </div>
                    </div>
                    <span className="shrink-0 font-mono text-xs text-slate-600 dark:text-slate-300">
                      PDF · DWG
                    </span>
                  </div>

                  <div className="px-4 py-3 flex items-center justify-between gap-3">
                    <div>
                      <div className="text-[13px] font-medium text-slate-900 dark:text-slate-100">
                        Định dạng xuất bảng tính
                      </div>
                      <div className="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
                        Thống kê cốt thép dầm và dữ liệu cửa
                      </div>
                    </div>
                    <span className="shrink-0 font-mono text-xs text-slate-600 dark:text-slate-300">
                      Excel (.xlsx)
                    </span>
                  </div>
                </div>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
