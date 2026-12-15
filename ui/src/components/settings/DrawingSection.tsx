import { Check, FileText } from "lucide-react";
import { FOCUS_RING, MOTION_COLORS } from "./shared";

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

interface DrawingSectionProps {
  pdfLongSide: number;
  onChangePdfLongSide: (longSide: number) => void;
  dwgFull: boolean;
  onChangeDwgFull: (full: boolean) => void;
  autocadColours: boolean;
  onChangeAutocadColours: (on: boolean) => void;
}

export function DrawingSection({
  pdfLongSide,
  onChangePdfLongSide,
  dwgFull,
  onChangeDwgFull,
  autocadColours,
  onChangeAutocadColours,
}: DrawingSectionProps) {
  return (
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

      <fieldset className="mt-6">
        <legend className="text-[13px] font-semibold text-slate-900 dark:text-slate-100">
          Nét vẽ DWG
        </legend>
        {[
          {
            full: false,
            label: "Theo vùng đang xem",
            desc: "Nhẹ và nhanh. Nét ngắn hiện ra khi phóng to.",
          },
          {
            full: true,
            label: "Đầy đủ toàn bộ",
            desc: "Vẽ mọi nét. Bản vẽ lớn tốn nhiều bộ nhớ và hiện dần, chậm hơn.",
          },
        ].map((opt) => (
          <label key={opt.label} className="mt-3 flex gap-2.5 cursor-pointer">
            <input
              type="radio"
              name="dwg-detail"
              className="mt-0.5 accent-emerald-600"
              checked={dwgFull === opt.full}
              onChange={() => onChangeDwgFull(opt.full)}
            />
            <span>
              <span className="block text-[13px] text-slate-900 dark:text-slate-100">{opt.label}</span>
              <span className="block text-xs text-slate-500 dark:text-slate-400">{opt.desc}</span>
            </span>
          </label>
        ))}
      </fieldset>

      <fieldset className="mt-6">
        <legend className="text-[13px] font-semibold text-slate-900 dark:text-slate-100">
          Màu nét DWG
        </legend>
        {[
          {
            cad: false,
            label: "Màu của app",
            desc: "Bảng màu cố định, dễ phân biệt các layer.",
          },
          {
            cad: true,
            label: "Theo AutoCAD",
            desc: "Màu của từng layer trong file. Màu trắng hoặc đen của CAD được đổi cho đọc được trên nền này.",
          },
        ].map((opt) => (
          <label key={opt.label} className="mt-3 flex gap-2.5 cursor-pointer">
            <input
              type="radio"
              name="dwg-colours"
              className="mt-0.5 accent-emerald-600"
              checked={autocadColours === opt.cad}
              onChange={() => onChangeAutocadColours(opt.cad)}
            />
            <span>
              <span className="block text-[13px] text-slate-900 dark:text-slate-100">{opt.label}</span>
              <span className="block text-xs text-slate-500 dark:text-slate-400">{opt.desc}</span>
            </span>
          </label>
        ))}
      </fieldset>
    </div>
  );
}
