import { useState } from "react";
import {
  ChevronDown,
  Pentagon,
  Ruler,
  SquareDashed,
} from "lucide-react";

interface WallMasonryWallStepProps {
  ready: boolean;
  expanded: boolean;
  onToggle: () => void;
}

const FOCUS_RING =
  "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50";

const INPUT_CLASS = `w-full h-8 px-2.5 rounded-lg text-xs bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-700 text-slate-800 dark:text-slate-100 ${FOCUS_RING}`;

const SAMPLE_WALLS = [
  { id: "brick-100", label: "Gạch ống", thickness: 100, length: 42.65 },
  { id: "brick-200", label: "Gạch ống", thickness: 200, length: 18.4 },
  { id: "block-200", label: "Gạch block", thickness: 200, length: 11.25 },
] as const;

export function WallMasonryWallStep({
  ready,
  expanded,
  onToggle,
}: WallMasonryWallStepProps) {
  const [floorName, setFloorName] = useState("Tầng 3");
  const [floorHeight, setFloorHeight] = useState("3.60");
  const [beamHeight, setBeamHeight] = useState("0.40");

  const hFloor = Number.parseFloat(floorHeight) || 0;
  const hBeam = Number.parseFloat(beamHeight) || 0;
  const netHeight = Math.max(0, hFloor - hBeam);
  const totalLength = SAMPLE_WALLS.reduce((sum, w) => sum + w.length, 0);
  const totalArea = totalLength * netHeight;

  return (
    <div className="space-y-2.5">
      {/* Step 2 header */}
      <button
        type="button"
        onClick={onToggle}
        aria-expanded={expanded}
        className={`w-full flex items-center justify-between gap-2 text-left rounded-md py-0.5 cursor-pointer ${FOCUS_RING}`}
      >
        <div className="flex items-center gap-2 min-w-0">
          <span
            className={`w-5 h-5 rounded-full grid place-items-center text-[11px] font-mono font-semibold shrink-0 ${
              ready
                ? "bg-[#1E3A8A]/10 text-[#1E3A8A] dark:bg-[#3b82f6]/15 dark:text-[#60a5fa]"
                : "bg-slate-100 text-slate-400 dark:bg-slate-800 dark:text-slate-500"
            }`}
          >
            3
          </span>
          <span
            className={`text-xs font-semibold truncate ${
              ready
                ? "text-slate-900 dark:text-slate-100"
                : "text-slate-500 dark:text-slate-400"
            }`}
          >
            Dữ liệu tường &amp; Cao độ
          </span>
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          <span className="px-1.5 py-0.5 rounded-md text-[10px] font-medium bg-slate-100 text-slate-500 dark:bg-slate-800 dark:text-slate-400">
            {ready ? "Mẫu UI" : "Chờ bước 1"}
          </span>
          <ChevronDown
            className={`w-3.5 h-3.5 text-slate-400 dark:text-slate-500 transition-transform duration-150 ${
              expanded ? "rotate-0" : "-rotate-90"
            }`}
            strokeWidth={1.5}
          />
        </div>
      </button>

      {expanded && (
        <div className="space-y-3 pt-0.5">
          {!ready && (
            <p className="text-[11px] text-amber-700 dark:text-amber-400 bg-amber-50/80 dark:bg-amber-950/30 border border-amber-500/20 rounded-lg px-2.5 py-1.5">
              Hoàn thành Bước 1 (Data cửa) trước khi chạy lấy dữ liệu tường.
            </p>
          )}

          {/* Floor & height parameters */}
          <div className="space-y-2">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
                Thông số tầng
              </span>
              <span className="text-[11px] font-mono tabular-nums text-[#1E3A8A] dark:text-[#60a5fa] font-medium">
                Cao xây: {netHeight.toFixed(2)} m
              </span>
            </div>

            <div className="grid grid-cols-3 gap-1.5">
              <label className="space-y-1">
                <span className="block text-[11px] text-slate-500 dark:text-slate-400">
                  Tầng / Khu
                </span>
                <input
                  type="text"
                  value={floorName}
                  onChange={(e) => setFloorName(e.target.value)}
                  placeholder="Tầng 3"
                  className={INPUT_CLASS}
                />
              </label>

              <label className="space-y-1">
                <span className="block text-[11px] text-slate-500 dark:text-slate-400">
                  Cao tầng (m)
                </span>
                <input
                  type="text"
                  inputMode="decimal"
                  value={floorHeight}
                  onChange={(e) =>
                    setFloorHeight(e.target.value.replace(/[^0-9.]/g, ""))
                  }
                  className={`${INPUT_CLASS} text-right font-mono tabular-nums`}
                />
              </label>

              <label className="space-y-1">
                <span className="block text-[11px] text-slate-500 dark:text-slate-400">
                  Trừ dầm (m)
                </span>
                <input
                  type="text"
                  inputMode="decimal"
                  value={beamHeight}
                  onChange={(e) =>
                    setBeamHeight(e.target.value.replace(/[^0-9.]/g, ""))
                  }
                  className={`${INPUT_CLASS} text-right font-mono tabular-nums`}
                />
              </label>
            </div>
          </div>

          {/* Drawing capture controls (prototype) */}
          <div className="space-y-2">
            <span className="block text-[11px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
              Lấy chiều dài tường từ bản vẽ
            </span>
            <div className="grid grid-cols-3 gap-1.5">
              <button
                type="button"
                disabled
                title="Chưa gắn logic"
                className="h-8 px-2 inline-flex items-center justify-center gap-1 rounded-lg text-[11px] font-semibold bg-[#1E3A8A] text-white disabled:opacity-45 disabled:cursor-default"
              >
                <Ruler className="w-3.5 h-3.5 shrink-0" strokeWidth={1.5} />
                <span className="truncate">Toàn trang</span>
              </button>
              <button
                type="button"
                disabled
                title="Chưa gắn logic"
                className="h-8 px-2 inline-flex items-center justify-center gap-1 rounded-lg text-[11px] font-semibold border border-slate-900/[0.12] dark:border-white/[0.12] bg-slate-50 dark:bg-slate-800/60 text-slate-700 dark:text-slate-200 disabled:opacity-45 disabled:cursor-default"
              >
                <Pentagon
                  className="w-3.5 h-3.5 shrink-0 text-[#1E3A8A] dark:text-[#60a5fa]"
                  strokeWidth={1.5}
                />
                <span className="truncate">Đa giác</span>
              </button>
              <button
                type="button"
                disabled
                title="Chưa gắn logic"
                className="h-8 px-2 inline-flex items-center justify-center gap-1 rounded-lg text-[11px] font-semibold border border-slate-900/[0.12] dark:border-white/[0.12] bg-slate-50 dark:bg-slate-800/60 text-slate-700 dark:text-slate-200 disabled:opacity-45 disabled:cursor-default"
              >
                <SquareDashed
                  className="w-3.5 h-3.5 shrink-0 text-[#1E3A8A] dark:text-[#60a5fa]"
                  strokeWidth={1.5}
                />
                <span className="truncate">Chữ nhật</span>
              </button>
            </div>
          </div>

          {/* Sample measured wall preview */}
          <div className="space-y-1.5">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
                Bảng tường (dữ liệu mẫu)
              </span>
              <span className="text-[11px] text-slate-400 dark:text-slate-500 truncate">
                {floorName || "—"}
              </span>
            </div>

            <div className="rounded-lg border border-dashed border-slate-300 dark:border-slate-700 overflow-hidden">
              <table className="w-full text-[11px] font-mono tabular-nums">
                <thead className="bg-slate-50 dark:bg-slate-800/80 text-slate-500 dark:text-slate-400">
                  <tr>
                    <th className="text-left px-2 py-1 font-sans font-semibold">
                      Loại
                    </th>
                    <th className="text-right px-2 py-1 font-semibold">Dày</th>
                    <th className="text-right px-2 py-1 font-semibold">
                      Dài (m)
                    </th>
                    <th className="text-right px-2 py-1 font-semibold">m²</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100 dark:divide-slate-800">
                  {SAMPLE_WALLS.map((w) => (
                    <tr key={w.id}>
                      <td className="px-2 py-1 font-sans font-medium text-slate-700 dark:text-slate-200">
                        {w.label}
                      </td>
                      <td className="px-2 py-1 text-right text-slate-500">
                        {w.thickness}
                      </td>
                      <td className="px-2 py-1 text-right text-slate-700 dark:text-slate-200">
                        {w.length.toFixed(2)}
                      </td>
                      <td className="px-2 py-1 text-right text-emerald-600 dark:text-emerald-400">
                        {(w.length * netHeight).toFixed(2)}
                      </td>
                    </tr>
                  ))}
                </tbody>
                <tfoot className="bg-slate-50/80 dark:bg-slate-800/50 font-semibold text-slate-700 dark:text-slate-200">
                  <tr>
                    <td colSpan={2} className="px-2 py-1 font-sans">
                      Tổng thô
                    </td>
                    <td className="px-2 py-1 text-right">
                      {totalLength.toFixed(2)}
                    </td>
                    <td className="px-2 py-1 text-right text-emerald-700 dark:text-emerald-400">
                      {totalArea.toFixed(2)}
                    </td>
                  </tr>
                </tfoot>
              </table>
            </div>

            <p className="text-[11px] text-slate-400 dark:text-slate-500 leading-relaxed">
              Giao diện mẫu bước 3 — các trường và cách đo tường từ bản vẽ sẽ
              được nối logic sau khi bạn chốt quy trình.
            </p>
          </div>
        </div>
      )}
    </div>
  );
}
