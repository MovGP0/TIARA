import { associate_schematic_labels, schematic_image_mask } from "../wasm.ts";
import type { Raster, Scan } from "./types";
import { detectSymbols } from "./symbols";
import { detectWires } from "./wires";
import { readLabels } from "./ocr";

function mask({ data, width, height }: ImageData): Raster {
  const ink = new Uint8Array(width * height);
  const stroke = schematic_image_mask(width, new Uint8Array(data.buffer, data.byteOffset, data.byteLength), ink);
  return { width, height, ink, stroke };
}

export async function scan(file: Blob): Promise<Scan> {
  if (file.size > 12 * 1024 * 1024) throw new Error("Choose an image up to 12 MiB.");
  const bytes = new Uint8Array(await file.slice(0, 12).arrayBuffer());
  const head = String.fromCharCode(...bytes);
  if (!head.startsWith("\x89PNG\r\n\x1a\n") && !head.startsWith("\xff\xd8\xff")
    && !(head.startsWith("RIFF") && head.endsWith("WEBP"))) throw new Error("Choose a PNG, JPEG or WebP image.");
  const image = await createImageBitmap(file);
  const canvas = document.createElement("canvas");
  const ctx = canvas.getContext("2d");
  try {
    if (!ctx || Math.min(image.width, image.height) < 16 || Math.max(image.width, image.height) > 2048) {
      throw new Error("Choose a circuit image between 16 and 2048 pixels per side.");
    }
    canvas.width = image.width;
    canvas.height = image.height;
    ctx.fillStyle = "white";
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(image, 0, 0);
  } finally { image.close(); }
  const { width, height } = canvas;
  const raster = mask(ctx.getImageData(0, 0, width, height));
  const symbols = detectSymbols(raster);
  if (symbols.length > 128) throw new Error("Crop to a circuit with up to 128 components.");
  const wires = detectWires(raster, symbols);
  const excluded = [...symbols.map(s => s.box), ...wires.map(({ a, b }) => ({
    left: a.x, right: b.x, top: a.y, bottom: b.y,
  }))];
  const readings = readLabels(raster, excluded);
  const result: Pick<Scan, "circuit" | "warnings"> = JSON.parse(
    associate_schematic_labels(JSON.stringify({ symbols, wires, readings })),
  );
  return { width, height, preview: canvas.toDataURL(), ...result };
}
