export type Spot = [number, number];

export interface PdfInfo {
  path: string;
  name: string;
  pageCount: number;
}

export interface PdfPageData {
  index: number;
  pageCount: number;
  dataUrl: string;
}

export interface BeamCode {
  name: string;
  spots: Spot[];
}

export interface ColumnMeta {
  index: number;
  name: string;
  available: boolean;
}

export interface ScheduleCheck {
  pages: number[];
  hasBeam: boolean;
  columns: ColumnMeta[];
}

export interface ExportBeamResult {
  output: string;
  suggestedName: string;
  rows: number;
  suspect: number;
  fromPictures: number;
  missing: string[];
  reprinted: string[];
}

export interface DoorItem {
  code: string;
  width: number;
  height: number;
  kind: string;
}

export interface ReadDoorsResult {
  count: number;
  doors: DoorItem[];
  skipped: string[];
}

export interface ExportDoorsResult {
  output: string;
  count: number;
  doors: DoorItem[];
  skipped: string[];
}

/** What a previously exported masonry workbook holds, and which step to resume. */
export interface MasonryProgress {
  path: string;
  name: string;
  doors: ReadDoorsResult | null;
  lintels: LintelTableRow[];
  pilasters: LintelTableRow[];
  completedSteps: number[];
  nextStep: number;
}

export interface WallEntry {
  thickness: number;
  metres: number;
}

export interface WallMeasureResult {
  page: number;
  notes: string[];
  brick: WallEntry[];
  block: WallEntry[];
}

export interface DwgSegment {
  from: [number, number];
  to: [number, number];
  layer: number;
  gap: number;
}

export interface DwgLabel {
  at: [number, number];
  height: number;
  rotation: number;
  text: string;
  layer: number;
}

export interface DwgPayload {
  path: string;
  name: string;
  bounds: [number, number, number, number];
  layers: string[];
  totalSegments: number;
  segments: DwgSegment[];
  labels: DwgLabel[];
  /** Wall colouring already saved in the file. */
  painted?: Array<{ layer: number; colour: string; quads: [number, number][][] }>;
  skipped: number;
  truncated: boolean;
  missing: string[];
  /** Referenced drawings: gắn sẵn (bound), đã nạp (loaded) or thiếu (missing). */
  /** The colour of each layer in the file, "#rrggbb", null where it gives none. */
  layerColours?: (string | null)[];
  xrefs?: Array<{ name: string; state: "bound" | "loaded" | "missing"; count: number }>;
}

export type ActiveDoc =
  | { kind: "none" }
  | { kind: "pdf"; info: PdfInfo }
  | { kind: "dwg"; data: DwgPayload };

/** How a region is picked: corner by corner, or two opposite corners of a rectangle. */
export type RegionShape = "polygon" | "rect";

/** What marks a wall to colour: hatches of this pattern on this layer. */
export interface PaintSymbol {
  layer: string;
  pattern: string;
}

export interface PaintedWalls {
  walls: PaintedWall[];
  other: number;
}

/** How a region is painted: by wall width, or by the height read from the wall labels. */
export type PaintMode = "width" | "height";

export interface PaintedWall {
  width: number;
  opening: boolean;
  /** Convex pieces, which may have more or fewer than four corners after clipping. */
  quads: Spot[][];
  saved?: { layer: string; colour: string };
  /**
   * Height in millimetres of the wall this piece belongs to; for an opening, the height inherited
   * from the wall of the same width touching one of its ends.
   * Vắng mặt: mảng tô theo bề rộng, hoặc ô cửa chưa có chiều cao; `null`: đã xét chiều cao nhưng
   * chưa đọc được (ô cửa: chưa kế thừa được chiều cao); số dương: chiều cao đã đọc được.
   */
  heightMm?: number | null;
}

export interface PaintLayerExport {
  layer: string;
  colour: [number, number, number];
  polygons: Spot[][];
}

export type RegionTarget = "beam" | "wall" | "paint" | "lintel";

export interface WallCodeGroup {
  id: string;
  code: string;
  symbols: PaintSymbol[];
}

export interface LintelTableRow {
  floor: string;
  kh: string;
  kt: string;
  kl1t: number;
  count: number;
  floorCount: number;
  floorHeightM?: number | null;
  beamSlabM?: number | null;
}

export interface FloorHeightEntry {
  floor: string;
  elevationM: number;
  heightM: number;
}

export interface FloorHeightsResult {
  floors: FloorHeightEntry[];
  usedOcr: boolean;
}

export interface LintelScanResult {
  rows: LintelTableRow[];
  pilasterRows: LintelTableRow[];
  incomplete: string[];
  warnings: string[];
}
