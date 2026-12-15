import { type ReactNode, useEffect, useId, useState } from "react";

interface PageRangeInputProps {
  range: [number, number];
  pageCount: number;
  onChange: (range: [number, number]) => void;
  className?: string;
  children?: ReactNode;
}

const INPUT_CLASS =
  "w-16 h-8 px-2 text-center font-mono tabular-nums text-xs rounded-lg bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-700 text-slate-800 dark:text-slate-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#1E3A8A]/40 dark:focus-visible:ring-[#3b82f6]/50";

function clampPage(value: number, maxPage: number): number {
  return Math.max(1, Math.min(maxPage, value));
}

export function PageRangeInput({
  range,
  pageCount,
  onChange,
  className = "",
  children,
}: PageRangeInputProps) {
  const maxPage = Math.max(1, pageCount);
  const fromId = useId();
  const toId = useId();

  const [fromDraft, setFromDraft] = useState(String(range[0]));
  const [toDraft, setToDraft] = useState(String(range[1]));

  useEffect(() => {
    setFromDraft(String(range[0]));
  }, [range[0]]);

  useEffect(() => {
    setToDraft(String(range[1]));
  }, [range[1]]);

  function commitFrom(raw: string) {
    const trimmed = raw.trim();
    if (!trimmed) {
      setFromDraft(String(range[0]));
      return;
    }
    const nextFrom = clampPage(Number.parseInt(trimmed, 10) || 1, maxPage);
    const nextTo = Math.max(nextFrom, clampPage(range[1], maxPage));
    setFromDraft(String(nextFrom));
    setToDraft(String(nextTo));
    onChange([nextFrom, nextTo]);
  }

  function commitTo(raw: string) {
    const trimmed = raw.trim();
    if (!trimmed) {
      setToDraft(String(range[1]));
      return;
    }
    const nextTo = clampPage(Number.parseInt(trimmed, 10) || 1, maxPage);
    const nextFrom = Math.min(clampPage(range[0], maxPage), nextTo);
    setFromDraft(String(nextFrom));
    setToDraft(String(nextTo));
    onChange([nextFrom, nextTo]);
  }

  function handleFromChange(rawInput: string) {
    const digits = rawInput.replace(/\D/g, "");
    setFromDraft(digits);
    if (!digits) return;
    const parsed = Number.parseInt(digits, 10);
    if (parsed >= 1 && parsed <= maxPage && parsed <= range[1]) {
      onChange([parsed, range[1]]);
    }
  }

  function handleToChange(rawInput: string) {
    const digits = rawInput.replace(/\D/g, "");
    setToDraft(digits);
    if (!digits) return;
    const parsed = Number.parseInt(digits, 10);
    if (parsed >= range[0] && parsed <= maxPage) {
      onChange([range[0], parsed]);
    }
  }

  function stepFrom(delta: number) {
    const base = Number.parseInt(fromDraft, 10) || range[0];
    const nextFrom = clampPage(base + delta, maxPage);
    const nextTo = Math.max(nextFrom, clampPage(range[1], maxPage));
    setFromDraft(String(nextFrom));
    setToDraft(String(nextTo));
    onChange([nextFrom, nextTo]);
  }

  function stepTo(delta: number) {
    const base = Number.parseInt(toDraft, 10) || range[1];
    const nextTo = clampPage(base + delta, maxPage);
    const nextFrom = Math.min(clampPage(range[0], maxPage), nextTo);
    setFromDraft(String(nextFrom));
    setToDraft(String(nextTo));
    onChange([nextFrom, nextTo]);
  }

  return (
    <div className={`flex items-center gap-2 ${className}`.trim()}>
      <label
        htmlFor={fromId}
        className="text-xs text-slate-500 dark:text-slate-400 shrink-0"
      >
        Từ trang
      </label>
      <input
        id={fromId}
        type="text"
        inputMode="numeric"
        pattern="[0-9]*"
        value={fromDraft}
        onChange={(e) => handleFromChange(e.target.value)}
        onBlur={() => commitFrom(fromDraft)}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            commitFrom(fromDraft);
          } else if (e.key === "ArrowUp") {
            e.preventDefault();
            stepFrom(1);
          } else if (e.key === "ArrowDown") {
            e.preventDefault();
            stepFrom(-1);
          }
        }}
        className={INPUT_CLASS}
      />
      <label
        htmlFor={toId}
        className="text-xs text-slate-500 dark:text-slate-400 shrink-0"
      >
        đến
      </label>
      <input
        id={toId}
        type="text"
        inputMode="numeric"
        pattern="[0-9]*"
        value={toDraft}
        onChange={(e) => handleToChange(e.target.value)}
        onBlur={() => commitTo(toDraft)}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            commitTo(toDraft);
          } else if (e.key === "ArrowUp") {
            e.preventDefault();
            stepTo(1);
          } else if (e.key === "ArrowDown") {
            e.preventDefault();
            stepTo(-1);
          }
        }}
        className={INPUT_CLASS}
      />
      {children}
    </div>
  );
}
