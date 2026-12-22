export type TextFormat = "Plain" | "Tina";

export type EquationFontFamily = "Text" | "Symbol";

export type EquationNode =
  | { type: "text"; value: string }
  | { type: "fraction"; numerator: EquationNode[]; denominator: EquationNode[] }
  | { type: "exponent"; base: EquationNode[]; exponent: EquationNode[] }
  | { type: "index"; base: EquationNode[]; index: EquationNode[] }
  | { type: "overlay"; base: EquationNode[]; accent: EquationNode[] }
  | { type: "symbol"; content: EquationNode[] }
  | { type: "anchor"; caption: EquationNode[]; destination: string };

export interface EquationText
{
  lines: EquationNode[][];
  fractionDistance: number;
  lineHeight: number;
  exponentSize: number;
  exponentOverlap: number;
  indexSize: number;
  indexOverlap: number;
  specialOverlap: number;
}

export interface EquationRun
{
  x: number;
  y: number;
  text: string;
  scale?: number;
  font?: EquationFontFamily;
  underlined?: boolean;
}
export interface EquationBar
{
  x: number;
  y: number;
  width: number;
}
export interface EquationLayout
{
  width: number;
  height: number;
  runs: EquationRun[];
  bars: EquationBar[];
  links: EquationLink[];
}

export interface EquationLink
{
  x: number;
  y: number;
  width: number;
  height: number;
  label: string;
  destination: string;
}
export interface FontMeasurement
{
  width: number;
  height: number;
}

export interface FontBox
{
  top: number;
  bottom: number;
}
export interface TextProbe extends FontBox
{
  text: string;
  width: number;
}
