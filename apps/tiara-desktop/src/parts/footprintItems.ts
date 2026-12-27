import { find, parse } from "./footprintRecord";
import type { FootprintRecord } from "./types";

export const titles: Record<string, string> = {
  pad: "Mechanical hole", at: "Board position", locked: "Lock", placed: "Placed", layer: "Copper side",
  descr: "Description", tags: "Tags", height: "Height", attr: "Attributes", property: "Property",
  private_layers: "Private layers", fp_text: "Text", fp_text_box: "Text box", fp_line: "Line", fp_rect: "Rectangle",
  fp_circle: "Circle", fp_arc: "Arc", fp_poly: "Polygon", fp_curve: "Bézier curve", zone: "Zone", group: "Group", model: "3D model",
  solder_mask_margin: "Mask expansion", solder_paste_margin: "Paste margin", solder_paste_margin_ratio: "Paste ratio", solder_paste_ratio: "Paste ratio",
  clearance: "Clearance", zone_connect: "Zone connection", thermal_width: "Thermal width", thermal_gap: "Thermal gap",
  autoplace_cost90: "90° placement cost", autoplace_cost180: "180° placement cost",
};
export const drawing: Record<string, string> = {
  line: "(start -1 0) (end 1 0)", rect: "(start -1 -1) (end 1 1)", circle: "(center 0 0) (end 1 0)",
  arc: "(start -1 0) (mid 0 -1) (end 1 0)", poly: "(pts (xy -1 -1) (xy 1 -1) (xy 1 1) (xy -1 1))",
  curve: "(pts (xy -1 0) (xy -1 -1) (xy 1 1) (xy 1 0))",
};
export function primitive(kind: string)
{
  const area = ["poly", "rect", "circle"].includes(kind);
  return "(gr_" + kind + " " + drawing[kind] + (area ? " (width 0) (fill yes))" : " (width 0.2))");
}

const font = '(effects (font (size 1 1) (thickness 0.15)))';
const defaults: Record<string, string> = {
  pad: '"" np_thru_hole circle (at 0 0) (size 2 2) (drill 2) (layers "*.Cu" "*.Mask")',
  locked: "yes", placed: "yes", descr: '""', tags: '""', attr: "smd", private_layers: '"User.1"',
  property: '"Field" "" (at 0 0) (layer "F.Fab") ' + font,
  fp_text: 'user "Note" (at 0 0) (layer "F.SilkS") ' + font,
  fp_text_box: '"Note" (start -3 -2) (end 3 2) (layer "F.SilkS") ' + font,
  model: '"model.step" (offset (xyz 0 0 0)) (scale (xyz 1 1 1)) (rotate (xyz 0 0 0))',
  zone: '(net 0) (net_name "") (layer "F.Cu") (hatch edge 0.5) (connect_pads (clearance 0)) (min_thickness 0.1) ' +
    '(keepout (tracks not_allowed) (vias not_allowed) (pads allowed) (copperpour not_allowed) (footprints allowed)) (polygon ' + drawing.poly + ')',
};

export function template(tag: string, records: FootprintRecord[])
{
  let body = defaults[tag] ?? "0";
  if (tag === "group")
  {
    const member = records.map(r => find(parse(r.text), ["uuid", 1])?.value).find(Boolean);
    body = '"Group" (uuid "' + crypto.randomUUID() + '") (members ' + (member ? JSON.stringify(member) : "") + ')';
  }
  const shape = drawing[tag.slice(3)];
  if (shape) { body = shape + ' (stroke (width 0.15) (type default)) (layer "F.SilkS")'; }
  return "(" + tag + " " + body + ")";
}

export function canAdd(tag: string, records: FootprintRecord[])
{
  if (tag === "solder_paste_ratio" || (tag === "solder_paste_margin_ratio" && records.some(record => record.tag === "solder_paste_ratio"))) { return false; }
  return tag !== "at" && tag !== "layer" && (tag.startsWith("fp_") ||
    ["pad", "group", "model", "property", "zone"].includes(tag) || !records.some(item => item.tag === tag));
}

export function removable(item: FootprintRecord)
{
  if (item.tag === "at" || item.tag === "layer") { return false; }
  if (["property", "fp_text"].includes(item.tag)) { return !/^(reference|value)$/i.test(find(parse(item.text), [1])?.value ?? ""); }
  if (item.tag !== "pad") { return true; }
  const pad = parse(item.text);
  return find(pad, [1])?.value === "" && find(pad, [2])?.value === "np_thru_hole"
    && !["net", "pinfunction", "pintype", "sim_electrical_type"].some(key => find(pad, [key]));
}

export function caption(item: FootprintRecord)
{
  const title = titles[item.tag] ?? item.tag;
  if (!["pad", "fp_text", "fp_text_box", "property", "group", "model"].includes(item.tag)) { return title; }
  const value = find(parse(item.text), [item.tag === "fp_text" ? 2 : 1])?.value;
  if (!value) { return title; }
  if (item.tag === "pad") { return "Pad " + value; }
  return title + " · " + value.split(/[\\/]/).at(-1);
}
