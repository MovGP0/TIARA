import type { EquationText, TextFormat } from "../formatted-text/types";
import type { AxisFont } from "./axes";
import type { Cursor } from "./resultPlot";

export type ResultTextPoint = readonly [number, number];

export interface ResultTextDraft
{
  body: string;
  format: TextFormat;
  font: AxisFont;
  background: string | null;
  border: boolean;
  dotted?: boolean;
}

export interface ResultTextContent extends ResultTextDraft { content: EquationText }
export interface ResultTextAnnotation extends ResultTextContent
{
  row?: number;
  anchor?: number;
  id: number;
  position: ResultTextPoint;
  sample?: number;
  needsAnchor?: boolean;
  /** Linked labels store the top-left and leader end in data units. */
  curvePosition?: boolean;
  pointTo?: ResultTextPoint;
}

export interface ArchiveLabel
{
  draft: ResultTextDraft;
  position: ResultTextPoint;
  row: number;
  anchor?: number;
  pointTo?: ResultTextPoint;
}

export interface PointerBinding
{
  anchor: number;
  row: number;
  position: ResultTextPoint;
  pointTo: ResultTextPoint;
  sample?: number;
}

export type ArchiveTextAction =
  | { type: "insert"; label: ArchiveLabel }
  | { type: "edit"; id: number; draft: ResultTextDraft }
  | ({ type: "point"; id: number } & Omit<PointerBinding, "sample">)
  | { type: "move"; id: number; position: ResultTextPoint }
  | { type: "delete"; id: number };

export function archiveTextDraft({ body, format, font, background, border }: ResultTextDraft): ResultTextDraft
{
  return { body, format, font, background, border };
}

export const initialResultText: ResultTextDraft = {
  body: "", format: "Plain", background: null, border: false,
  font: { family: "Arial", sizePoints: 10, bold: false, italic: false, underline: false, strikeout: false, color: null },
};

export interface ResultTextTools
{
  pending?: ResultTextContent & { cursor?: Cursor };
  place: (point: ResultTextPoint, row?: number, anchor?: number) => void;
  pointer?: { id?: number; choose: (id: number) => void; attach: (binding: PointerBinding) => void };
  edit: (annotation: ResultTextAnnotation) => void;
  move: (id: number, point: ResultTextPoint) => void;
  remove: (id: number) => void;
  open?: () => void;
}

export interface DiagramText
{
  annotations: readonly ResultTextAnnotation[];
  tools?: ResultTextTools;
}
