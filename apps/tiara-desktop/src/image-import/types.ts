/** All coordinates refer to integer pixels of the preview, including box edges. */
export interface Point { x: number; y: number }
export interface Box { left: number; top: number; right: number; bottom: number }
export type Kind = "R" | "V" | "GND" | "C" | "L";
/** Row-major mask, 1 for ink, 0 for paper. Stroke is the estimated line width. */
export interface Raster { width: number; height: number; ink: Uint8Array; stroke: number }
export interface Detection { kind: Kind; a: Point; b: Point; score: number; box: Box }
export interface Reading { text: string; box: Box; score: number }
export interface Part { kind: Kind; label: string; value: string; a: Point; b: Point }
export interface Wire { a: Point; b: Point }
export interface NetLabel { text: string; at: Point }
export interface Candidate { parts: Part[]; wires: Wire[]; labels: NetLabel[] }
export interface Scan {
  width: number;
  height: number;
  preview: string;
  circuit: Candidate;
  warnings: string[];
}
