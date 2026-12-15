import { Eye, EyeOff, Layers } from "lucide-react";
import type { DwgPayload } from "../types";

const XREF_STATE = { bound: "Gắn sẵn", loaded: "Đã nạp", missing: "Thiếu" } as const;

interface DwgLayerPanelProps {
  dwgData: DwgPayload | null;
  hiddenLayers: Set<number>;
  onToggleLayer: (index: number) => void;
  onShowAllLayers: () => void;
  onOpenDwg: () => void;
}

export function DwgLayerPanel({
  dwgData,
  hiddenLayers,
  onToggleLayer,
  onShowAllLayers,
  onOpenDwg,
}: DwgLayerPanelProps) {
  if (!dwgData) {
    return (
      <div className="p-4">
        <div className="rounded-xl border border-slate-900/[0.08] dark:border-white/[0.08] bg-white dark:bg-slate-900/60 p-5 text-center space-y-3">
          <div className="w-9 h-9 mx-auto rounded-lg bg-slate-100 dark:bg-slate-800 grid place-items-center text-slate-500 dark:text-slate-400">
            <Layers className="w-4 h-4" strokeWidth={1.5} />
          </div>
          <div className="space-y-1">
            <p className="text-[13px] font-medium text-slate-900 dark:text-slate-100">
              Chưa mở bản vẽ DWG
            </p>
            <p className="text-xs text-slate-500 dark:text-slate-400">
              Mở tệp DWG để xem và bật tắt từng lớp bản vẽ
            </p>
          </div>
          <button
            type="button"
            onClick={onOpenDwg}
            className="inline-flex items-center justify-center h-8 px-3 rounded-lg text-xs font-medium bg-[#1E3A8A] text-white hover:bg-[#1e3a8a]/90 dark:bg-[#2563eb] dark:hover:bg-[#1d4ed8] transition-colors duration-150 cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50"
          >
            Mở DWG
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="p-4 space-y-3">
      <div className="rounded-xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900/60 p-3.5">
        <div className="flex items-center justify-between mb-2">
          <h2 className="text-xs font-semibold text-slate-600 dark:text-slate-300">
            Quản lý Layer DWG
          </h2>
          <button
            type="button"
            onClick={onShowAllLayers}
            className="text-xs font-medium text-[#1E3A8A] dark:text-[#60a5fa] hover:underline cursor-pointer"
          >
            Hiện tất cả
          </button>
        </div>

        <div className="space-y-1 max-h-[420px] overflow-y-auto pr-1">
          {dwgData.layers.map((layerName, idx) => {
            const hidden = hiddenLayers.has(idx);
            return (
              <button
                key={`${idx}-${layerName}`}
                type="button"
                onClick={() => onToggleLayer(idx)}
                className={`w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg text-xs transition-colors cursor-pointer ${
                  hidden
                    ? "opacity-45 bg-slate-100 dark:bg-slate-800/40"
                    : "bg-slate-50 hover:bg-slate-100 dark:bg-slate-800/80 dark:hover:bg-slate-800"
                }`}
              >
                <span className="font-mono truncate">{layerName}</span>
                {hidden ? (
                  <EyeOff
                    className="w-4 h-4 text-slate-400 shrink-0"
                    strokeWidth={1.5}
                  />
                ) : (
                  <Eye
                    className="w-4 h-4 text-slate-600 dark:text-slate-300 shrink-0"
                    strokeWidth={1.5}
                  />
                )}
              </button>
            );
          })}
        </div>

      </div>

      {!!dwgData.xrefs?.length && (
        <div className="rounded-xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900/60 p-3.5">
          <h2 className="text-xs font-semibold text-slate-600 dark:text-slate-300 mb-2">
            Bản vẽ tham chiếu (Xref)
            <span className="ml-1.5 font-mono font-normal text-slate-400">{dwgData.xrefs.length}</span>
          </h2>
          <div className="space-y-1 max-h-[260px] overflow-y-auto pr-1">
            {dwgData.xrefs.map((x) => (
              <div
                key={x.name}
                className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg text-xs bg-slate-50 dark:bg-slate-800/80"
              >
                <span className="font-mono truncate" title={x.name}>
                  {x.name}
                  {x.count > 1 && <span className="text-slate-400"> ×{x.count}</span>}
                </span>
                <span
                  className={`shrink-0 font-medium ${
                    x.state === "missing"
                      ? "text-amber-600 dark:text-amber-400"
                      : "text-emerald-600 dark:text-emerald-400"
                  }`}
                >
                  {XREF_STATE[x.state]}
                </span>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
