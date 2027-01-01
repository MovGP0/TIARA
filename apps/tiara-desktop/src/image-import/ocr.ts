import { SchematicLabelReader } from "../wasm.ts";
import type { Box, Raster, Reading } from "./types";

let templates: SchematicLabelReader | undefined;

function alphabet(): SchematicLabelReader | undefined {
  if (templates) return templates;
  const chars = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZkmunpfhzegµΩ.+";
  const fonts = ["Consolas, monospace", "monospace", "Arial, sans-serif", "Segoe UI, sans-serif"];
  const sizes = [16, 22, 32];
  const canvas = document.createElement("canvas");
  const cell = 48;
  canvas.width = chars.length * cell;
  canvas.height = fonts.length * sizes.length * cell;
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  if (!ctx) return undefined;
  ctx.textAlign = "center";
  const lines = fonts.flatMap(family => sizes.map(size => size + "px " + family));
  lines.forEach((font, row) => {
    ctx.font = font;
    for (let i = 0; i < chars.length; i++) ctx.fillText(chars[i], cell * (i + 0.5), cell * row + 36);
  });
  const { data } = ctx.getImageData(0, 0, canvas.width, canvas.height);
  templates = new SchematicLabelReader(chars, cell, new Uint8Array(data.buffer, data.byteOffset, data.byteLength));
  return templates;
}

export function readLabels({ width, height, ink, stroke }: Raster, excluded: Box[]): Reading[] {
  const reader = alphabet();
  return reader ? JSON.parse(reader.read(width, height, stroke, ink, JSON.stringify(excluded))) : [];
}
