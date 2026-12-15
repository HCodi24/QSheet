import type { LintelScan } from "../hooks/useLintelScan";
import type { WallMasonryExcel } from "../hooks/useWallMasonryExcel";
import type { PdfInfo, RegionShape } from "../types";
import { WallMasonrySection } from "./excel/WallMasonrySection";

interface ExcelPanelProps {
  openPdfs: PdfInfo[];
  wallMasonry: WallMasonryExcel;
  dwgName: string | null;
  hasDwg: boolean;
  lintelScan: LintelScan;
  lintelShape: RegionShape;
  selectingLintel: boolean;
  hasLintelRegion: boolean;
  onSelectLintelRegion: (shape: RegionShape) => void;
  onCancelRegion: () => void;
  onClearRegion: () => void;
}

export function ExcelPanel({
  openPdfs,
  wallMasonry,
  dwgName,
  hasDwg,
  lintelScan,
  lintelShape,
  selectingLintel,
  hasLintelRegion,
  onSelectLintelRegion,
  onCancelRegion,
  onClearRegion,
}: ExcelPanelProps) {
  return (
    <div className="flex flex-col gap-3 p-4">
      <WallMasonrySection
        openPdfs={openPdfs}
        masonry={wallMasonry}
        dwgName={dwgName}
        hasDwg={hasDwg}
        lintelScan={lintelScan}
        lintelShape={lintelShape}
        selectingLintel={selectingLintel}
        hasLintelRegion={hasLintelRegion}
        onSelectLintelRegion={onSelectLintelRegion}
        onCancelRegion={onCancelRegion}
        onClearRegion={onClearRegion}
      />
    </div>
  );
}
