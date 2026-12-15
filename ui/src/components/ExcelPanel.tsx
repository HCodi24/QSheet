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
  onSelectLintelRegion: (shape: RegionShape) => void;
  onLintelShapeChange: (shape: RegionShape) => void;
  onCancelRegion: () => void;
}

export function ExcelPanel({
  openPdfs,
  wallMasonry,
  dwgName,
  hasDwg,
  lintelScan,
  lintelShape,
  selectingLintel,
  onSelectLintelRegion,
  onLintelShapeChange,
  onCancelRegion,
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
        onSelectLintelRegion={onSelectLintelRegion}
        onLintelShapeChange={onLintelShapeChange}
        onCancelRegion={onCancelRegion}
      />
    </div>
  );
}
