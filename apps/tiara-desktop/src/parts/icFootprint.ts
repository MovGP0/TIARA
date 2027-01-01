/** Native preview and creation request shared with the Rust wizard. */
export type Family = "DIP" | "SIP" | "ZIP" | "PGA" | "SPGA" | "SOP" | "LCC" | "QFP" | "BGA" | "SBGA";
export type Shape = "round" | "square" | "octagon" | "rect" | "roundRect";
export type Unit = "mm" | "mil";
export type Field = "bodyWidth" | "bodyLength" | "height" | "mark" | "pitchX" | "pitchY" | "spanX" | "spanY"
  | "padWidth" | "padLength" | "drillWidth" | "drillLength" | "columns" | "rows";
export type IcSpec = Record<Field, number> & {
  name: string; family: Family; unit: Unit; shape: Shape; numbering: "numeric" | "grid"; clockwise: boolean;
};
