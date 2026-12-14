import { PaintBeamSection } from "./PaintBeamSection";
import { PaintWallSection, type PaintRegionProps } from "./PaintWallSection";
import type { Paint } from "../../hooks/usePaint";

interface PaintPanelProps extends PaintRegionProps {
  /** Painting works on DWG drawings only. */
  hasDwg: boolean;
  paint: Paint;
}

export function PaintPanel({ hasDwg, ...region }: PaintPanelProps) {
  return (
    <div className="flex flex-col gap-3 p-4">
      <PaintWallSection hasDwg={hasDwg} {...region} />
      <PaintBeamSection hasDwg={hasDwg} />
    </div>
  );
}
