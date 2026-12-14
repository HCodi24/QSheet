import { useCallback, useEffect, useState, type RefObject } from "react";

export type InspectorSide = "left" | "right";

export interface InspectorDockDrag {
  x: number;
  y: number;
  targetSide: InspectorSide;
}

export const DEFAULT_INSPECTOR_WIDTH = 368;
export const MIN_INSPECTOR_WIDTH = 280;
export const MAX_INSPECTOR_WIDTH = 640;

function readSavedSide(): InspectorSide {
  try {
    return localStorage.getItem("qsheet.inspector.side") === "left"
      ? "left"
      : "right";
  } catch {
    return "right";
  }
}

function readSavedWidth(): number {
  try {
    const raw = Number(localStorage.getItem("qsheet.inspector.width"));
    if (
      Number.isFinite(raw) &&
      raw >= MIN_INSPECTOR_WIDTH &&
      raw <= MAX_INSPECTOR_WIDTH
    ) {
      return raw;
    }
  } catch {}
  return DEFAULT_INSPECTOR_WIDTH;
}

function readSavedCollapsed(): boolean {
  try {
    return localStorage.getItem("qsheet.inspector.collapsed") === "true";
  } catch {
    return false;
  }
}

export function useInspectorLayout(
  workspaceRef: RefObject<HTMLDivElement | null>
) {
  const [side, setSide] = useState<InspectorSide>(readSavedSide);
  const [width, setWidth] = useState<number>(readSavedWidth);
  const [collapsed, setCollapsed] = useState<boolean>(readSavedCollapsed);
  const [resizing, setResizing] = useState(false);
  const [dockDrag, setDockDrag] = useState<InspectorDockDrag | null>(null);

  useEffect(() => {
    try {
      localStorage.setItem("qsheet.inspector.side", side);
    } catch {}
  }, [side]);

  useEffect(() => {
    try {
      localStorage.setItem("qsheet.inspector.width", String(Math.round(width)));
    } catch {}
  }, [width]);

  useEffect(() => {
    try {
      localStorage.setItem("qsheet.inspector.collapsed", String(collapsed));
    } catch {}
  }, [collapsed]);

  const clampWidth = useCallback(
    (desired: number) => {
      const wsWidth = workspaceRef.current?.clientWidth ?? 1200;
      const dynamicMax = Math.max(
        MIN_INSPECTOR_WIDTH + 40,
        Math.min(MAX_INSPECTOR_WIDTH, wsWidth - 320)
      );
      return Math.round(
        Math.max(MIN_INSPECTOR_WIDTH, Math.min(dynamicMax, desired))
      );
    },
    [workspaceRef]
  );

  // Re-clamp width when window resizes
  useEffect(() => {
    const onWindowResize = () => {
      setWidth((w) => clampWidth(w));
    };
    window.addEventListener("resize", onWindowResize);
    return () => window.removeEventListener("resize", onWindowResize);
  }, [clampWidth]);

  const resetWidth = useCallback(() => {
    setWidth(DEFAULT_INSPECTOR_WIDTH);
  }, []);

  const nudgeWidth = useCallback(
    (delta: number) => {
      setWidth((w) => clampWidth(w + delta));
    },
    [clampWidth]
  );

  const startResize = useCallback(
    (e: React.PointerEvent<HTMLDivElement>) => {
      if (e.button !== 0) return;
      e.preventDefault();
      const startX = e.clientX;
      const startWidth = width;
      setResizing(true);
      document.body.style.cursor = "col-resize";
      document.body.style.userSelect = "none";

      const onMove = (ev: PointerEvent) => {
        const delta =
          side === "right" ? startX - ev.clientX : ev.clientX - startX;
        setWidth(clampWidth(startWidth + delta));
      };

      const onUp = () => {
        setResizing(false);
        document.body.style.cursor = "";
        document.body.style.userSelect = "";
        window.removeEventListener("pointermove", onMove);
        window.removeEventListener("pointerup", onUp);
        window.removeEventListener("pointercancel", onUp);
      };

      window.addEventListener("pointermove", onMove);
      window.addEventListener("pointerup", onUp);
      window.addEventListener("pointercancel", onUp);
    },
    [side, width, clampWidth]
  );

  const startDockDrag = useCallback(
    (e: React.PointerEvent<HTMLDivElement>) => {
      if (e.button !== 0) return;
      if ((e.target as HTMLElement).closest("button")) return;

      const startX = e.clientX;
      const startY = e.clientY;
      let started = false;
      let latestSide: InspectorSide = side;

      const cleanup = () => {
        document.body.style.cursor = "";
        document.body.style.userSelect = "";
        setDockDrag(null);
        window.removeEventListener("pointermove", onMove);
        window.removeEventListener("pointerup", onUp);
        window.removeEventListener("pointercancel", onCancel);
        window.removeEventListener("keydown", onKeyDown);
      };

      const onMove = (ev: PointerEvent) => {
        if (!started) {
          if (Math.hypot(ev.clientX - startX, ev.clientY - startY) < 6) return;
          started = true;
          document.body.style.cursor = "grabbing";
          document.body.style.userSelect = "none";
        }
        const rect = workspaceRef.current?.getBoundingClientRect();
        latestSide =
          rect && ev.clientX < rect.left + rect.width / 2 ? "left" : "right";
        setDockDrag({ x: ev.clientX, y: ev.clientY, targetSide: latestSide });
      };

      const onUp = () => {
        if (started) {
          setSide(latestSide);
        }
        cleanup();
      };

      const onCancel = () => {
        cleanup();
      };

      const onKeyDown = (ev: KeyboardEvent) => {
        if (ev.key === "Escape") cleanup();
      };

      window.addEventListener("pointermove", onMove);
      window.addEventListener("pointerup", onUp);
      window.addEventListener("pointercancel", onCancel);
      window.addEventListener("keydown", onKeyDown);
    },
    [side, workspaceRef]
  );

  return {
    side,
    width,
    collapsed,
    resizing,
    dockDrag,
    setCollapsed,
    resetWidth,
    nudgeWidth,
    startResize,
    startDockDrag,
  };
}
