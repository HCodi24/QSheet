const SHORTCUTS = [
  {
    key: "Ctrl+S",
    title: "Lưu file đang mở",
    desc: "DWG đã tô được lưu kèm lớp tô; bản gốc không bị ghi đè",
  },
  {
    key: "Ctrl+Shift+S",
    title: "Lưu thành file khác",
    desc: "Chọn tên và nơi lưu mới",
  },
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

export function ShortcutsSection() {
  return (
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
  );
}
