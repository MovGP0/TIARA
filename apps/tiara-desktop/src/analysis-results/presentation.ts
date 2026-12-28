export interface ResultDefaults { curveWidth: number; vectorStyle: number }
export type DefaultChange = { type: "width" | "vectorStyle"; value: number };
export type PenStyle = "solid" | "dash" | "dot" | "dashDot" | "dashDotDot" | "clear" | "insideFrame";
export interface PlotPen { color: string | null; lineStyle: PenStyle; lineWidth: number }
export type DrawingKind = "line" | "circle";
export interface Markers { marker: number; count: number; size: number }
export const defaultMarkers: Markers = { marker: 0, count: 7, size: 7 };
export interface CurvePresentation extends PlotPen
{
  title: string; visible: boolean;
  markers?: Markers; shift?: number;
  bus?: import("./digitalBus").DigitalBus;
  rangeOffset: string | null; selectedChannels: string[];
}
export type CurveStyle = Omit<CurvePresentation, "visible">;
export function curveStyle(title: string, width: number, pen?: PlotPen): CurveStyle
{
  return { title, color: null, lineStyle: "solid", lineWidth: width, ...pen, rangeOffset: null, selectedChannels: [] };
}
export const widthChoices = ["Hairline", "1", "2", "3", "4", "5", "6"];
export const vectorChoices = ["Amplitude", "Real + Imaginary", "Amplitude + Phase"];
export const penChoices: [PenStyle, string][] = [["solid", "Solid"], ["dash", "Dash"], ["dot", "Dot"], ["dashDot", "Dash-dot"], ["dashDotDot", "Dash-dot-dot"], ["clear", "Clear"], ["insideFrame", "Inside frame"]];
export const dashes: Partial<Record<PenStyle, string>> = { dash: "8 4", dot: "2 3", dashDot: "8 3 2 3", dashDotDot: "8 3 2 3 2 3" };
