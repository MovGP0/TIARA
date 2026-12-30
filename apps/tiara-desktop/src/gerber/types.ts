/** Millimetres, Y axis pointing up, as produced by the native Gerber reader. */
export interface GerberPoint { x: number; y: number }

export interface GerberBounds { min: GerberPoint; max: GerberPoint }

export type GerberPolarity = "dark" | "clear";

export type GerberAperture =
  | { kind: "circle"; diameter: number }
  | { kind: "rectangle"; width: number; height: number }
  | { kind: "obround"; width: number; height: number }
  | { kind: "polygon"; diameter: number; vertices: number; rotation_degrees: number };

export type GerberPrimitive =
  | { kind: "stroke"; polarity: GerberPolarity; start: GerberPoint; end: GerberPoint; width: number }
  | { kind: "region"; polarity: GerberPolarity; points: GerberPoint[] }
  | { kind: "flash"; polarity: GerberPolarity; position: GerberPoint; aperture: GerberAperture };

export interface GerberLayer
{
  /** File name of the layer as opened by the user. */
  name: string;
  kind?: "artwork" | "drill";
  function?: string;
  polarity?: "positive" | "negative";
  geometry: { bounds: GerberBounds; primitives: GerberPrimitive[] };
}

export interface GerberPreview
{
  jobText?: string;
  session: string;
  layers: GerberLayer[];
}
