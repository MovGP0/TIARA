import type { Box, Candidate, Detection, Part, Raster, Reading, Scan, Wire } from "./types";
import { detectSymbols } from "./symbols";
import { detectWires } from "./wires";
import { readLabels } from "./ocr";

// Sample perpendicular to long ink runs so that letters contribute much
// less to the stroke estimate than the actual circuit traces.
function estimateStroke(ink: Uint8Array, width: number, height: number) {
  const votes = Array<number>(13).fill(0);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const i = y * width + x;
      if (!ink[i]) continue;
      if ((!x || !ink[i - 1]) && y >= 8 && y + 8 < height && ink[i - 8 * width] && ink[i + 8 * width]) {
        let n = 1;
        while (n < votes.length && x + n < width && ink[i + n]) n++;
        if (n < votes.length) votes[n]++;
      }
      if ((!y || !ink[i - width]) && x >= 8 && x + 8 < width && ink[i - 8] && ink[i + 8]) {
        let n = 1;
        while (n < votes.length && y + n < height && ink[i + n * width]) n++;
        if (n < votes.length) votes[n]++;
      }
    }
  }
  return votes.indexOf(Math.max(...votes)) || 2;
}

function mask({ data, width, height }: ImageData): Raster {
  const ink = new Uint8Array(width * height);
  const histogram = new Uint32Array(256);
  for (let i = 0; i < ink.length; i++) {
    const j = i * 4;
    ink[i] = Math.round(0.299 * data[j] + 0.587 * data[j + 1] + 0.114 * data[j + 2]);
    histogram[ink[i]]++;
  }
  const background = histogram.indexOf(Math.max(...histogram));
  const inverted = background < 128;
  let extreme = inverted ? 255 : 0;
  let count = 0;
  while (extreme !== background && (count += histogram[extreme]) < ink.length * 0.001) {
    extreme += inverted ? -1 : 1;
  }
  const threshold = (background + extreme) / 2;
  for (let i = 0; i < ink.length; i++) {
    ink[i] = (inverted ? ink[i] > threshold : ink[i] < threshold) ? 1 : 0;
  }
  return { width, height, ink, stroke: estimateStroke(ink, width, height) };
}

function distance({ box }: Reading, target: Box) {
  return Math.hypot(Math.max(0, target.left - box.right, box.left - target.right),
    Math.max(0, target.top - box.bottom, box.top - target.bottom));
}

function associate(symbols: Detection[], wires: Wire[], readings: Reading[], warnings: string[]): Candidate {
  const parts: Part[] = symbols.map(({ kind, a, b }) => ({ kind, a, b, label: "", value: "" }));
  const labels: Candidate["labels"] = [];
  const pins = [...wires, ...parts].flatMap(({ a, b }) => [a, b]);
  const names = new Set<string>();
  const ignored: string[] = [];
  for (const reading of readings.sort((a, b) => b.score - a.score)) {
    const { text, box } = reading;
    const range = (box.bottom - box.top + 1) * 5;
    const reference = /^[RCLV]\d+$/i.test(text);
    const value = /^[-+]?(?:\d+\.?\d*|\.\d+)(?:[pnumkMGTµ]|meg)?([VFHΩ]?)$/.exec(text);
    if (reference || value) {
      const unit = value?.[1];
      const kind = reference ? text[0].toUpperCase() : unit && ({ V: "V", H: "L", F: "C", "Ω": "R" } as Record<string, string>)[unit];
      const field = reference ? "label" : "value";
      const i = symbols.map((s, index) => ({ index, gap: distance(reading, s.box) }))
        .filter(({ index, gap }) => gap < range && !parts[index][field] && parts[index].kind !== "GND"
          && (!kind || kind === parts[index].kind)).sort((a, b) => a.gap - b.gap)[0]?.index;
      if (i !== undefined && (!reference || !names.has(text.toUpperCase()))) {
        parts[i][field] = reference ? text.toUpperCase() : unit ? text.slice(0, -1) : text;
        if (reference) names.add(parts[i].label);
        if (reading.score < 0.75) warnings.push(`Check the reading “${text}”.`);
        continue;
      }
    } else if (reading.score >= 0.8 && /^[A-Za-z][A-Za-z0-9_]*$/.test(text)) {
      const nearest = pins.map(at => ({ at, gap: distance(reading, {
        left: at.x, right: at.x, top: at.y, bottom: at.y,
      }) })).sort((a, b) => a.gap - b.gap)[0];
      if (nearest && nearest.gap <= range / 3 && labels.length < 128) {
        labels.push({ text, at: nearest.at });
        continue;
      }
    }
    ignored.push(text);
  }
  for (const part of parts) {
    if (part.kind === "GND") { part.label = "GND"; continue; }
    if (!part.label) {
      let n = 1;
      while (names.has(part.kind + n)) n++;
      part.label = part.kind + n;
      names.add(part.label);
      warnings.push(`Assigned ${part.label} because its reference was unclear.`);
    }
    if (!part.value) warnings.push(`Enter a value for ${part.label}.`);
  }
  if (ignored.length) warnings.push(`Unassigned text: ${ignored.slice(0, 10).join(", ")}${ignored.length > 10 ? "…" : ""}.`);
  if (labels.some((label, i) => labels.slice(0, i).some(l => l.text === label.text))) {
    warnings.push("Matching net labels will electrically connect their terminals. Check every repeated name.");
  }
  return { parts, wires, labels };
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
  const warnings: string[] = [];
  if (!symbols.length) warnings.push("No supported symbols detected. Add components manually or try a clearer image.");
  if (symbols.some(s => s.score < 0.75)) warnings.push("Some symbols were unclear. Check their type and pin order.");
  const circuit = associate(symbols, wires, readLabels(raster, excluded), warnings);
  return { width, height, preview: canvas.toDataURL(), circuit, warnings };
}
