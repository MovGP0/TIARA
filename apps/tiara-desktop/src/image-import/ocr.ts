import type { Box, Raster, Reading } from "./types";

const width = (b: Box) => b.right - b.left + 1;
const height = (b: Box) => b.bottom - b.top + 1;

function union(a: Box, b: Box): Box {
  return {
    left: Math.min(a.left, b.left), top: Math.min(a.top, b.top),
    right: Math.max(a.right, b.right), bottom: Math.max(a.bottom, b.bottom),
  };
}

// Work on a private mask. Wires may be supplied as center lines.
function textMask({ width: w, height: h, ink, stroke }: Raster, excluded: Box[]): Uint8Array {
  const mask = ink.slice();
  const pad = Math.ceil(stroke / 2);
  for (const box of excluded) {
    const left = Math.max(0, box.left - pad);
    const right = Math.min(w, box.right + pad + 1);
    if (left >= right) continue;
    const bottom = Math.min(h - 1, box.bottom + pad);
    for (let y = Math.max(0, box.top - pad); y <= bottom; y++) {
      mask.fill(0, y * w + left, y * w + right);
    }
  }
  return mask;
}

// Eight-connected ink preserves narrow diagonals. Mark visited ink with 2 so
// the same mask can serve both flood fill and shape comparison.
function components(mask: Uint8Array, w: number): Box[] {
  const stack: number[] = [];
  const boxes: Box[] = [];
  for (let i = 0; i < mask.length; i++) {
    if (mask[i] !== 1) continue;
    mask[i] = 2;
    stack.push(i);
    let left = w, right = 0, top = mask.length, bottom = 0;
    while (stack.length) {
      const index = stack.pop()!;
      const x = index % w, y = Math.floor(index / w);
      left = Math.min(left, x);
      right = Math.max(right, x);
      top = Math.min(top, y);
      bottom = Math.max(bottom, y);
      for (let j = index - w; j <= index + w; j += w) {
        for (let k = x === 0 ? j : j - 1; k <= (x === w - 1 ? j : j + 1); k++) {
          if (mask[k] === 1) {
            mask[k] = 2;
            stack.push(k);
          }
        }
      }
    }
    const box = { left, top, right, bottom };
    if (height(box) > 96 || width(box) > 128) continue;
    if (width(box) > 10 * height(box) || height(box) > 14 * width(box)) continue;
    boxes.push(box);
    if (boxes.length > 2048) return []; // Too noisy for bounded template matching.
  }
  return boxes;
}

interface Word { box: Box; letters: Box[] }

function words(boxes: Box[]): Word[] {
  const result: Word[] = [];
  for (const box of boxes.sort((a, b) => a.left - b.left)) {
    let best: Word | undefined;
    let distance = Infinity;
    for (const word of result) {
      const h = Math.max(height(word.box), height(box));
      const gap = box.left - word.box.right - 1;
      const offset = Math.abs(word.box.bottom - box.bottom);
      const last = word.letters[word.letters.length - 1];
      // Narrow decimal points leave extra space on either side in fixed-pitch fonts.
      const small = Math.min(height(last), height(box)) < 0.35 * h;
      const narrow = Math.min(width(last), width(box)) < 0.4 * h;
      const separation = small ? 0.63 : narrow ? 0.50 : 0.41;
      const sign = width(last) >= 2.5 * height(last) && width(last) <= h;
      if (gap < -0.15 * h || gap > separation * h || offset > (sign ? 0.60 : 0.40) * h) continue;
      if (gap + offset < distance) {
        distance = gap + offset;
        best = word;
      }
    }
    if (best) {
      best.letters.push(box);
      best.box = union(best.box, box);
    } else {
      result.push({ box, letters: [box] });
    }
  }
  return result.filter(word => height(word.box) >= 7 && word.letters.length <= 48);
}

// Area-average each tight ink rectangle onto a common grid. Cosine similarity
// tolerates modest changes in stroke weight between printing and scanning.
const cols = 12, rows = 16;
function shape(mask: Uint8Array, stride: number, box: Box): Float32Array {
  const cells = new Float32Array(cols * rows);
  const sx = cols / width(box), sy = rows / height(box);
  for (let y = box.top; y <= box.bottom; y++) {
    for (let x = box.left; x <= box.right; x++) {
      if (!mask[y * stride + x]) continue;
      const l = (x - box.left) * sx, t = (y - box.top) * sy;
      for (let j = Math.floor(t); j < Math.min(rows, t + sy); j++) {
        const overlap = Math.min(j + 1, t + sy) - Math.max(j, t);
        for (let i = Math.floor(l); i < Math.min(cols, l + sx); i++) {
          cells[j * cols + i] += overlap * (Math.min(i + 1, l + sx) - Math.max(i, l));
        }
      }
    }
  }
  const norm = Math.hypot(...cells);
  return cells.map(v => v / norm);
}

interface Glyph {
  text: string;
  vector: Float32Array;
  aspect: number;
  relativeHeight: number;
}

let templates: Glyph[] | undefined;
function alphabet(): Glyph[] {
  if (templates) return templates;
  const chars = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZkmunpfhzegµΩ.+";
  const fonts = ["Consolas, monospace", "monospace", "Arial, sans-serif", "Segoe UI, sans-serif"];
  const sizes = [16, 22, 32];
  const canvas = document.createElement("canvas");
  const cell = 48;
  canvas.width = chars.length * cell;
  canvas.height = fonts.length * sizes.length * cell;
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  if (!ctx) return [];
  ctx.textAlign = "center";
  const lines = fonts.flatMap(family => sizes.map(size => size + "px " + family));
  lines.forEach((font, row) => {
    ctx.font = font;
    for (let i = 0; i < chars.length; i++) ctx.fillText(chars[i], cell * (i + 0.5), cell * row + 36);
  });
  const { data } = ctx.getImageData(0, 0, canvas.width, canvas.height);
  const glyphs: Glyph[] = [];
  const mask = new Uint8Array(canvas.width * canvas.height);
  // Keep both a light and a heavy cut of each antialiased glyph.
  for (const threshold of [100, 128]) {
    for (let i = 0; i < mask.length; i++) mask[i] = Number(data[4 * i + 3] >= threshold);
    appendGlyphs(glyphs, mask, canvas.width, canvas.height, chars, cell);
  }
  templates = glyphs;
  return glyphs;
}

function appendGlyphs(glyphs: Glyph[], mask: Uint8Array, stride: number, rows: number, chars: string, cell: number) {
  for (let row = 0; row < rows / cell; row++) {
    let capHeight = 1;
    for (let i = 0; i < chars.length; i++) {
      let left = stride, right = 0, top = rows, bottom = 0;
      for (let y = cell * row; y < cell * (row + 1); y++) {
        for (let x = cell * i; x < cell * (i + 1); x++) {
          if (!mask[y * stride + x]) continue;
          left = Math.min(left, x);
          right = Math.max(right, x);
          top = Math.min(top, y);
          bottom = Math.max(bottom, y);
        }
      }
      if (left > right) continue;
      const box = { left, top, right, bottom };
      if (i === 0) capHeight = height(box);
      glyphs.push({
        text: chars[i], vector: shape(mask, stride, box),
        aspect: width(box) / height(box), relativeHeight: height(box) / capHeight,
      });
    }
  }
}

function classify(vector: Float32Array, box: Box, word: Box, baseline: number) {
  let score = 0, text = "";
  const aspect = width(box) / height(box);
  const relativeHeight = height(box) / height(word);
  if (relativeHeight <= 0.32) {
    // At small sizes a minus and a decimal can have identical pixel shapes.
    const level = ((box.top + box.bottom + 1) / 2 - word.top) / (baseline - word.top + 1);
    if (level >= 0.76 && aspect >= 0.45 && aspect <= 2) return { text: ".", score: 0.85 };
    if (level >= 0.25 && level < 0.76 && aspect > 1.4) return { text: "-", score: 0.85 };
    return { text, score };
  }
  for (const glyph of alphabet()) {
    const penalty = 0.28 * Math.abs(Math.log(aspect / glyph.aspect))
      + 0.35 * Math.abs(relativeHeight - glyph.relativeHeight);
    if (1 - penalty <= score) continue;
    let similarity = 0;
    for (let i = 0; i < vector.length; i++) similarity += glyph.vector[i] * vector[i];
    if (similarity - penalty > score) {
      score = Math.min(1, similarity - penalty);
      text = glyph.text;
    }
  }
  return { text, score };
}

export function readLabels(raster: Raster, excluded: Box[]): Reading[] {
  if (raster.width <= 0 || raster.height <= 0 || raster.ink.length !== raster.width * raster.height) return [];
  const mask = textMask(raster, excluded);
  const results: Reading[] = [];
  for (const { box, letters } of words(components(mask, raster.width))) {
    // Descenders such as the p in 2.2pF fall below the line of digits.
    const bottoms = letters.filter(b => height(b) >= 0.5 * height(box)).map(b => b.bottom).sort((a, b) => a - b);
    if (!bottoms.length) continue;
    const baseline = bottoms[Math.floor((bottoms.length - 1) / 2)];
    const matches = letters.map(b => classify(shape(mask, raster.width, b), b, box, baseline));
    if (matches.some(m => m.score < 0.55)) continue;
    const score = matches.reduce((sum, m) => sum + m.score, 0) / matches.length;
    if (score < 0.70) continue;
    const text = matches.map(m => m.text).join("");
    if (/^(?:[A-Za-z]|[+-]?\.?\d)/.test(text)) results.push({ box, text, score });
  }
  results.sort((a, b) => a.box.top - b.box.top);
  const ordered: Reading[] = [];
  for (let i = 0; i < results.length;) {
    const line = results[i].box;
    let end = i + 1;
    while (end < results.length && results[end].box.top - line.top < 0.35 * height(line)) end++;
    ordered.push(...results.slice(i, end).sort((a, b) => a.box.left - b.box.left));
    i = end;
  }
  return ordered;
}
