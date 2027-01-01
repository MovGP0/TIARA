import {
  footprint_can_add, footprint_caption, footprint_catalog, footprint_primitive,
  footprint_removable, footprint_template,
} from "../wasm.ts";
import type { FootprintRecord } from "./types";

const catalog: { titles: [string, string][]; drawing: [string, string][] } = JSON.parse(footprint_catalog());
export const titles = Object.fromEntries(catalog.titles);
export const drawing = Object.fromEntries(catalog.drawing);
export const primitive = footprint_primitive;

export function template(tag: string, records: FootprintRecord[]) {
  return tag === "group"
    ? footprint_template(tag, JSON.stringify(records.map(r => r.text)), crypto.randomUUID())
    : footprint_template(tag, "[]", "");
}

export const canAdd = (tag: string, records: FootprintRecord[]) => footprint_can_add(tag, records.map(r => r.tag));
export const removable = (item: FootprintRecord) => footprint_removable(item.tag, item.text);
export const caption = (item: FootprintRecord) => footprint_caption(item.tag, item.text);
