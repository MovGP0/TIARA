import type { MeasurementUnit } from "./measurements";

export type Paper = "A4" | "A3" | "A5" | "Letter" | "Legal" | "Tabloid";
export type Orientation = "Portrait" | "Landscape";
export type MarginEdge = "left" | "top" | "right" | "bottom";
export interface PageSetup
{
  paper: Paper;
  orientation: Orientation;
  margins: Record<MarginEdge, number>;
}
export interface PageInfo
{
  setup: PageSetup;
  papers: { paper: Paper; widthMm: number; heightMm: number }[];
  orientations: Orientation[];
  widthMm: number;
  heightMm: number;
  widthUnits: number;
  heightUnits: number;
  printableWidthMm: number;
  printableHeightMm: number;
}
export type PageChange = { type: "paper"; value: Paper } | { type: "orientation"; value: Orientation }
  | { type: "margin"; edge: MarginEdge; value: string; unit: MeasurementUnit };
