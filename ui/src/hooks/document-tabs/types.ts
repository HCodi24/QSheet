import type { MutableRefObject } from "react";
import { DEFAULT_COLUMNS } from "../../api";
import type {
  ActiveDoc,
  BeamCode,
  ColumnMeta,
  ExportBeamResult,
  ExportDoorsResult,
  RegionShape,
  RegionTarget,
  Spot,
  WallMeasureResult,
} from "../../types";

export interface PanPoint {
  x: number;
  y: number;
}

export interface BeamTabState {
  codes: BeamCode[];
  inRegion: boolean;
  scanning: boolean;
  scheduleRange: [number, number];
  columns: ColumnMeta[];
  ticked: boolean[];
  schedulePages: number[] | null;
  checkingCols: boolean;
  exporting: boolean;
  exportResult: ExportBeamResult | null;
  error: string | null;
}

export interface WallTabState {
  doorRange: [number, number];
  exportingDoors: boolean;
  doorResult: ExportDoorsResult | null;
  measuringWalls: boolean;
  wallResult: WallMeasureResult | null;
  error: string | null;
}

export interface DocumentTab {
  id: string;
  kind: "pdf" | "dwg";
  path: string;
  name: string;
  doc: ActiveDoc;
  loading: boolean;
  pageIndex: number;
  pdfDataUrl: string | null;
  pdfLongSideRendered: number;
  zoom: number;
  pan: PanPoint;
  drawingRegion: boolean;
  regionTarget: RegionTarget;
  paintShape?: RegionShape;
  regionPoints: Spot[];
  regionClosed: boolean;
  highlightSpot: { spot: Spot; label: string } | null;
  hiddenLayers: Set<number>;
  beam: BeamTabState;
  wall: WallTabState;
}

export type TabUpdater = (
  tabId: string,
  updater: (tab: DocumentTab) => DocumentTab
) => void;

export interface TabStoreContext {
  activeTabIdRef: MutableRefObject<string | null>;
  getTab: (tabId: string | null) => DocumentTab | null;
  updateTab: TabUpdater;
}

export function createEmptyBeamState(
  columns: ColumnMeta[] = DEFAULT_COLUMNS
): BeamTabState {
  return {
    codes: [],
    inRegion: false,
    scanning: false,
    scheduleRange: [1, 1],
    columns,
    ticked: columns.map(() => true),
    schedulePages: null,
    checkingCols: false,
    exporting: false,
    exportResult: null,
    error: null,
  };
}

export function createEmptyWallState(): WallTabState {
  return {
    doorRange: [1, 1],
    exportingDoors: false,
    doorResult: null,
    measuringWalls: false,
    wallResult: null,
    error: null,
  };
}

export function basename(path: string): string {
  const clean = path.replace(/^DEMO:\/\//i, "");
  const parts = clean.split(/[/\\]/);
  return parts[parts.length - 1] || clean;
}

export function normalizePath(path: string): string {
  return path.trim().replace(/\//g, "\\").toLowerCase();
}

let tabSeq = 0;
export function nextTabId(): string {
  tabSeq += 1;
  return `doc-${tabSeq}-${Date.now().toString(36)}`;
}
