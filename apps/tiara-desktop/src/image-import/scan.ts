import type { Scan } from "./types";
import { alphabet } from "./ocr";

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
  const { data } = ctx.getImageData(0, 0, width, height);
  const rgba = new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
  const result: Pick<Scan, "circuit" | "warnings"> = JSON.parse(alphabet().scan(width, height, rgba));
  return { width, height, preview: canvas.toDataURL(), ...result };
}
