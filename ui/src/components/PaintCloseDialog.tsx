import { useEffect, useRef } from "react";

export function PaintCloseDialog({ names, busy, error, onCancel, onDiscard, onSave }: {
  names: string[];
  busy: boolean;
  error: string | null;
  onCancel: () => void;
  onDiscard: () => void;
  onSave: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const element = dialog.current;
    if (!element) return;
    element.showModal();
    return () => element.close();
  }, []);

  const button = "rounded-lg px-3 py-2 text-xs font-medium disabled:opacity-45";

  return (
    <dialog
      ref={dialog}
      aria-labelledby="paint-close-title"
      onCancel={(event) => { event.preventDefault(); if (!busy) onCancel(); }}
      className="m-auto w-[min(26rem,calc(100%-2rem))] rounded-xl border border-slate-200 bg-white p-4 text-slate-900 shadow-xl backdrop:bg-slate-950/50 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-100"
    >
      <h2 id="paint-close-title" className="text-sm font-semibold">
        {names.length ? "Lớp tô chưa lưu" : "Đóng bản vẽ"}
      </h2>
      {names.length > 0 && (
        <ul className="my-3 max-h-36 space-y-1 overflow-y-auto break-all text-xs text-slate-600 dark:text-slate-300">
          {names.map((name, index) => <li key={index}>{name}</li>)}
        </ul>
      )}
      {busy && <p role="status" className="my-3 text-xs text-slate-500 dark:text-slate-400">Đang xử lý bản vẽ…</p>}
      {error && <p role="alert" className="my-3 text-xs text-red-700 dark:text-red-300">{error}</p>}
      <div className="mt-4 flex flex-wrap justify-end gap-2">
        <button autoFocus type="button" disabled={busy} onClick={onCancel} className={`${button} border border-slate-200 dark:border-slate-700`}>
          Quay lại
        </button>
        <button type="button" disabled={busy} onClick={onDiscard} className={`${button} bg-slate-100 dark:bg-slate-800`}>
          {names.length ? "Bỏ thay đổi" : "Đóng"}
        </button>
        {names.length > 0 && (
          <button type="button" disabled={busy} onClick={onSave} className={`${button} bg-[#1E3A8A] text-white`}>
            Lưu và đóng
          </button>
        )}
      </div>
    </dialog>
  );
}
