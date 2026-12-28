export const families = {
  DIP: "DIP", SIP: "SIP", ZIP: "ZIP", PGA: "PGA", SPGA: "Staggered PGA",
  SOP: "SOP", LCC: "LCC", QFP: "QFP", BGA: "BGA", SBGA: "Staggered BGA",
};
export type Family = keyof typeof families;
export type Shape = "round" | "square" | "octagon" | "rect" | "roundRect";
export type Unit = "mm" | "mil";
const dimensions = ["bodyWidth","bodyLength","height","mark","pitchX","pitchY","spanX","spanY",
  "padWidth","padLength","drillWidth","drillLength"] as const;
export type Field = typeof dimensions[number] | "columns" | "rows";
export type IcSpec = Record<Field, number> & {
  name: string; family: Family; unit: Unit; shape: Shape; numbering: "numeric" | "grid"; clockwise: boolean;
};

export function pattern(family: Family)
{
  const staggered = family === "SPGA" || family === "SBGA";
  const grid = staggered || family === "PGA" || family === "BGA";
  const dual = family === "DIP" || family === "SOP";
  const quad = family === "LCC" || family === "QFP";
  const through = ["DIP","SIP","ZIP","PGA","SPGA"].includes(family);
  return { grid, staggered, dual, quad, through };
}

export function padCount({family,columns,rows}: IcSpec)
{
  const { grid, staggered, dual, quad } = pattern(family);
  if (staggered) { return Math.ceil(columns * rows / 2); }
  if (grid) { return columns * rows; }
  if (dual) { return 2 * rows; }
  if (quad) { return 2 * (columns + rows); }
  return columns;
}

export function defaultName(spec: IcSpec)
{
  const count = padCount(spec);
  return "IC_" + spec.family + (Number.isInteger(count) && count > 0 ? count : "");
}

// The native encoder rounds to a nanometre. Convert all dimensions, including
// currently linked pad lengths, without scaling counts or numeric identifiers.
export function convert(spec: IcSpec, unit: Unit)
{
  if (unit === spec.unit) { return spec; }
  const next = { ...spec, unit };
  for (const key of dimensions)
  {
    const nm = Math.round(spec[key] * (unit === "mm" ? 25400 : 1000000));
    next[key] = unit === "mm" ? nm / 1000000 : Number((nm / 25400).toFixed(8));
  }
  return next;
}

// Starting points for exploration, not guaranteed manufacturer land patterns.
export function preset(family: Family, unit: Unit): IcSpec
{
  const { grid, through } = pattern(family);
  const base: IcSpec = {
    family, unit: "mm", name: "", bodyWidth: 6.35, bodyLength: 10.16, height: 4, mark: 0.5,
    columns: 2, rows: 4, pitchX: 7.62, pitchY: 2.54, spanX: 0, spanY: 0,
    padWidth: 1.6, padLength: 1.6, shape: "round", drillWidth: through ? 0.8 : 0, drillLength: through ? 0.8 : 0,
    numbering: grid ? "grid" : "numeric", clockwise: false,
  };
  const quad = { bodyWidth:7, bodyLength:7, height:1.5, columns:8, rows:8, pitchX:0.8, pitchY:0.8,
    spanX:8.5, spanY:8.5, padWidth:1.5, padLength:0.45 };
  const balls = { bodyWidth:6, bodyLength:6, height:1.2, padWidth:0.5, padLength:0.5 };
  const presets: Record<Family, Partial<IcSpec>> = {
    DIP: { mark:1 },
    SIP: { bodyWidth:20.32, bodyLength:2.54, columns:8, rows:1, pitchX:2.54, pitchY:0 },
    ZIP: { bodyWidth:10.16, bodyLength:5.08, columns:8, rows:2, pitchX:1.27, pitchY:2.54 },
    PGA: { bodyWidth:12.7, bodyLength:12.7, height:3, columns:5, rows:5, pitchX:2.54, pitchY:2.54 },
    SPGA: { bodyWidth:12.6, bodyLength:12.6, height:3, columns:7, rows:7, pitchX:1.8, pitchY:1.8 },
    SOP: { bodyWidth:3.9, bodyLength:4.9, height:1.75, pitchX:5.4, pitchY:1.27, shape:"roundRect", padWidth:1.5, padLength:0.6 },
    LCC: { ...quad, shape:"rect" },
    QFP: { ...quad, shape:"roundRect" },
    BGA: { ...balls, columns:5, rows:5, pitchX:1, pitchY:1 },
    SBGA: { ...balls, columns:7, rows:7, pitchX:0.8, pitchY:0.8 },
  };
  const spec = { ...base, ...presets[family] };
  return convert({ ...spec, name: defaultName(spec) }, unit);
}

export function validate(spec: IcSpec)
{
  if (!/^[a-zA-Z0-9+_.-]+$/.test(spec.name) || spec.name.endsWith("."))
  {
    return "Use letters A–Z, digits, +, _, - or a period inside the footprint name.";
  }
  const count = padCount(spec);
  if (![spec.columns,spec.rows].every(n => Number.isInteger(n) && n > 0) || count > 4096)
  {
    return "Use positive whole numbers for pad counts, with at most 4,096 pads.";
  }
  const {through,quad} = pattern(spec.family);
  const required: Field[] = ["bodyWidth","bodyLength","height","pitchX","padWidth","padLength"];
  if (spec.family !== "SIP") { required.push("pitchY"); }
  if (through) { required.push("drillWidth","drillLength"); }
  if (quad) { required.push("spanX","spanY"); }
  if (required.some(key => !Number.isFinite(spec[key]) || spec[key] <= 0))
  {
    return "Enter a positive value for every dimension except the optional orientation mark.";
  }
  if (!Number.isFinite(spec.mark) || spec.mark < 0 || 2*spec.mark >= Math.min(spec.bodyWidth,spec.bodyLength))
  {
    return "The orientation mark must be zero or less than half the shorter body side.";
  }
  return "";
}
