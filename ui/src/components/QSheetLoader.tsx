interface QSheetLoaderProps {
  size?: number;
  label?: string;
  sublabel?: string;
  className?: string;
}

export function QSheetLoader({
  size = 52,
  label,
  sublabel,
  className = "",
}: QSheetLoaderProps) {
  return (
    <div
      role="status"
      aria-live="polite"
      className={`inline-flex flex-col items-center justify-center gap-2.5 select-none ${className}`}
    >
      <svg
        viewBox="0 0 64 64"
        width={size}
        height={size}
        fill="none"
        aria-hidden="true"
        className="shrink-0"
      >
        {/* Corner drafting brackets */}
        <g
          className="stroke-slate-400/55 dark:stroke-slate-500/55"
          strokeWidth="1.5"
          strokeLinecap="round"
          strokeLinejoin="round"
        >
          <path d="M7 14 V7 H14" />
          <path d="M50 7 H57 V14" />
          <path d="M7 50 V57 H14" />
        </g>

        {/* Q blueprint ring track & sweeping arc */}
        <circle
          cx="29"
          cy="29"
          r="15"
          strokeWidth="3.5"
          className="stroke-[#1E3A8A]/15 dark:stroke-[#60a5fa]/20"
        />
        <circle
          cx="29"
          cy="29"
          r="15"
          strokeWidth="3.5"
          strokeLinecap="round"
          className="qsheet-loader-arc stroke-[#1E3A8A] dark:stroke-[#3b82f6]"
        />

        {/* Precision center drafting node */}
        <circle
          cx="29"
          cy="29"
          r="2.2"
          className="qsheet-loader-node fill-[#1E3A8A] dark:fill-[#60a5fa]"
        />

        {/* 2x2 Excel spreadsheet cells filling in sequence */}
        <g transform="translate(36 36)">
          <rect
            x="0"
            y="0"
            width="9"
            height="7"
            rx="1.75"
            className="qsheet-loader-cell qsheet-loader-c1 fill-emerald-500 dark:fill-emerald-400"
          />
          <rect
            x="11"
            y="0"
            width="9"
            height="7"
            rx="1.75"
            className="qsheet-loader-cell qsheet-loader-c2 fill-emerald-500 dark:fill-emerald-400"
          />
          <rect
            x="0"
            y="9"
            width="9"
            height="7"
            rx="1.75"
            className="qsheet-loader-cell qsheet-loader-c3 fill-emerald-500 dark:fill-emerald-400"
          />
          <rect
            x="11"
            y="9"
            width="9"
            height="7"
            rx="1.75"
            className="qsheet-loader-cell qsheet-loader-c4 fill-emerald-500 dark:fill-emerald-400"
          />
        </g>
      </svg>

      {label && (
        <div className="text-center space-y-0.5">
          <div className="text-xs font-medium text-slate-800 dark:text-slate-100">
            {label}
          </div>
          {sublabel && (
            <div className="text-[11px] font-mono tabular-nums text-slate-500 dark:text-slate-400">
              {sublabel}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

interface QSheetSpinnerProps {
  className?: string;
}

export function QSheetSpinner({ className = "w-4 h-4" }: QSheetSpinnerProps) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      aria-hidden="true"
      className={`shrink-0 ${className}`}
    >
      <circle
        cx="11"
        cy="11"
        r="7"
        stroke="currentColor"
        strokeOpacity="0.2"
        strokeWidth="2"
      />
      <circle
        cx="11"
        cy="11"
        r="7"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        className="qsheet-spinner-arc"
      />
      <rect
        x="15.5"
        y="15.5"
        width="4.5"
        height="4.5"
        rx="1.2"
        fill="currentColor"
        className="qsheet-spinner-cell"
      />
    </svg>
  );
}
