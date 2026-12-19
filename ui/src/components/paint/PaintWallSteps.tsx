import { X } from "lucide-react";
import type { Paint } from "../../hooks/usePaint";

const BUTTON =
  "w-full h-8 rounded-lg text-xs font-medium cursor-pointer disabled:opacity-45 disabled:cursor-default focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#1E3A8A]/40";
const PLAIN = `${BUTTON} border border-slate-900/[0.12] dark:border-white/[0.12] text-slate-700 dark:text-slate-200 hover:bg-slate-50 dark:hover:bg-slate-800`;
const SOLID = `${BUTTON} bg-[#1E3A8A] hover:bg-[#172e6e] text-white`;
const HEADING = "mt-2 text-xs font-semibold text-slate-900 dark:text-slate-100";
const NOTE = "text-xs text-slate-500 dark:text-slate-400 leading-relaxed";

/** Steps after the region: which hatches are walls, their colours, then paint and save. */
export function PaintWallSteps({ paint, hasRegion }: { paint: Paint; hasRegion: boolean }) {
  const { symbols, colours, result, picking, busy } = paint;
  const sessionWalls = result?.walls.filter((wall) => !wall.saved) ?? [];
  const count = (width: number) => sessionWalls.filter((w) => w.width === width && !w.opening).length;
  const openings = sessionWalls.filter((w) => w.opening).length;

  return (
    <>
      <h4 className={HEADING}>Kí hiệu tường</h4>
      {symbols.map((s, i) => (
        <div key={`${s.layer}/${s.pattern}`} className="flex items-center gap-2 text-xs text-slate-700 dark:text-slate-200">
          <span className="font-medium shrink-0">{s.pattern}</span>
          <span className="truncate text-slate-500 dark:text-slate-400">layer {s.layer}</span>
          <button
            type="button"
            aria-label={`Bỏ kí hiệu ${s.pattern} layer ${s.layer}`}
            onClick={() => paint.removeSymbol(i)}
            className="ml-auto w-6 h-6 grid place-items-center rounded-md hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
          >
            <X className="w-3.5 h-3.5" strokeWidth={1.5} />
          </button>
        </div>
      ))}
      <button type="button" className={PLAIN} onClick={paint.togglePicking} aria-pressed={picking}>
        {picking ? "Huỷ (Esc)" : "+ Thêm kí hiệu"}
      </button>
      {picking && <p className={NOTE}>Bấm vào một mảng gạch của tường trên bản vẽ.</p>}

      <h4 className={HEADING}>Màu theo bề rộng</h4>
      <p className={NOTE}>Đổi màu áp dụng cho cả các mảng cùng bề rộng đã tô trong phiên này.</p>
      <div className="flex gap-4">
        {[100, 200].map((width) => (
          <label key={width} className="flex items-center gap-2 text-xs text-slate-700 dark:text-slate-200">
            <input
              type="color"
              value={colours[width]}
              onChange={(e) => paint.setColour(width, e.target.value)}
              className="w-7 h-7 cursor-pointer bg-transparent"
            />
            Tường {width}
          </label>
        ))}
      </div>

      <button type="button" className={SOLID} disabled={!hasRegion || !symbols.length || busy} onClick={paint.paintRegion}>
        {busy ? "Đang xử lý…" : "Tô trong vùng"}
      </button>
      {hasRegion && <p className={NOTE}>Mảng tường chạm vùng khoanh có thể được tô cả phần bên ngoài.</p>}

      {result && (
        <>
          {!!sessionWalls.length && (
            <p className={NOTE}>
              Đã tô {count(100)} mảng 100, {count(200)} mảng 200 và {openings} ô cửa.
              {result.other > 0 && ` Lượt cuối bỏ qua ${result.other} mảng có bề rộng khác.`}
            </p>
          )}
          <label className="flex items-center gap-2 text-xs text-slate-700 dark:text-slate-200 cursor-pointer">
            <input type="checkbox" checked={paint.visible} onChange={(e) => paint.setVisible(e.target.checked)} />
            Hiện lớp tô
          </label>
          <button type="button" className={SOLID} disabled={busy || !paint.dirty} onClick={() => paint.save()}>
            {paint.dirty ? "Lưu thay đổi" : "Lưu"}
          </button>
          <button type="button" className={PLAIN} disabled={busy} onClick={() => paint.save(true)}>
            Lưu thành…
          </button>
          <button type="button" className={PLAIN} disabled={busy || !result.walls.length} onClick={paint.clear}>
            Xoá lớp tô
          </button>
        </>
      )}
      {paint.message && <p className="text-xs text-amber-700 dark:text-amber-400 break-all">{paint.message}</p>}
    </>
  );
}
