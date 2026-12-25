export const windows = ["Rectangular", "Blackman-Harris", "Hanning", "Hamming", "Flat top", "Triangular"] as const;
export type WindowName = typeof windows[number];

// In-place radix-2 transform. The inverse includes the 1/N normalization.
function radix(re: Float64Array, im: Float64Array, inverse = false)
{
  const n = re.length;
  for (let i = 1, j = 0; i < n; i++)
  {
    let bit = n >> 1;
    while (j & bit) { j ^= bit; bit >>= 1; }
    j ^= bit;
    if (i < j)
    {
      [re[i], re[j]] = [re[j], re[i]];
      [im[i], im[j]] = [im[j], im[i]];
    }
  }
  for (let size = 2; size <= n; size *= 2)
  {
    const half = size / 2;
    for (let j = 0; j < half; j++)
    {
      const angle = (inverse ? 1 : -1) * Math.PI * j / half;
      const c = Math.cos(angle), s = Math.sin(angle);
      for (let i = j; i < n; i += size)
      {
        const k = i + half;
        const a = re[k] * c - im[k] * s, b = re[k] * s + im[k] * c;
        re[k] = re[i] - a; im[k] = im[i] - b;
        re[i] += a; im[i] += b;
      }
    }
  }
  if (inverse) { for (let i = 0; i < n; i++) { re[i] /= n; im[i] /= n; } }
}

// Bluestein convolution preserves the true DFT grid for non-power-of-two
// records, including the scope's default 501 samples.
function transform(re: Float64Array, im: Float64Array)
{
  const n = re.length;
  if ((n & (n - 1)) === 0) { radix(re, im); return; }
  const m = 2 ** Math.ceil(Math.log2(2 * n - 1));
  const a = new Float64Array(m), b = new Float64Array(m);
  const c = new Float64Array(m), d = new Float64Array(m);
  function phase(i: number) { return Math.PI * (i * i % (2 * n)) / n; }
  for (let i = 0; i < n; i++)
  {
    c[i] = Math.cos(phase(i)); d[i] = Math.sin(phase(i));
    if (i) { c[m - i] = c[i]; d[m - i] = d[i]; }
    a[i] = re[i] * c[i] + im[i] * d[i];
    b[i] = im[i] * c[i] - re[i] * d[i];
  }
  radix(a, b); radix(c, d);
  for (let i = 0; i < m; i++)
  {
    const real = a[i] * c[i] - b[i] * d[i];
    b[i] = a[i] * d[i] + b[i] * c[i];
    a[i] = real;
  }
  radix(a, b, true);
  for (let i = 0; i < n; i++)
  {
    const cos = Math.cos(phase(i)), sin = Math.sin(phase(i));
    re[i] = a[i] * cos + b[i] * sin;
    im[i] = b[i] * cos - a[i] * sin;
  }
}

function weight(name: WindowName, fraction: number)
{
  const t = 2 * Math.PI * fraction;
  switch (name)
  {
    case "Rectangular": return 1;
    case "Hanning": return 0.5 - 0.5 * Math.cos(t);
    case "Hamming": return 0.54 - 0.46 * Math.cos(t);
    case "Blackman-Harris": return 0.35875 - 0.48829 * Math.cos(t) + 0.14128 * Math.cos(2*t) - 0.01168 * Math.cos(3*t);
    case "Flat top": return 0.21557895 - 0.41663158 * Math.cos(t) + 0.277263158 * Math.cos(2*t)
      - 0.083578947 * Math.cos(3*t) + 0.006947368 * Math.cos(4*t);
    case "Triangular": return 1 - Math.abs(2 * fraction - 1);
  }
}

function validate(data: number[], dt: number)
{
  if (data.length < 2 || !data.every(Number.isFinite) || !(dt > 0) || !Number.isFinite(dt))
  {
    throw Error("A complete, uniformly sampled record is required");
  }
}

export function spectrum(data: number[], dt: number, window: WindowName)
{
  validate(data, dt);
  const n = data.length;
  if (n < 10 && window !== "Rectangular") { throw Error("Use at least ten samples for this window"); }
  let sum = 0;
  const re = Float64Array.from(data, (v, i) => {
    const w = weight(window, i / n);
    sum += w;
    return v * w;
  });
  const im = new Float64Array(n);
  transform(re, im);
  const amplitudes = Array.from({ length: Math.floor(n / 2) + 1 }, (_, i) =>
    Math.hypot(re[i], im[i]) / sum * (i === 0 || 2 * i === n ? 1 : 2));
  if (!amplitudes.every(Number.isFinite)) { throw Error("Spectrum outside numerical range"); }
  return { amplitudes, spacing: 1 / (dt * n) };
}

export const filters = ["Low-pass", "High-pass", "Band-pass", "Band-stop"] as const;
export type Filter = typeof filters[number];

// An ideal zero-phase DFT mask. The finite input repeats periodically.
// Preserve conjugate pairs and reconstruct via conjugate-forward-conjugate.
export function filtered(data: number[], dt: number, kind: Filter, low: number, high: number)
{
  validate(data, dt);
  const limit = 0.5 / dt;
  if (!(low > 0 && low < limit) || (kind.startsWith("Band") && !(high > low && high < limit)))
  {
    throw Error("Use ordered positive cutoffs below " + +limit.toPrecision(6) + " Hz");
  }
  const n = data.length;
  const re = Float64Array.from(data), im = new Float64Array(n);
  transform(re, im);
  for (let i = 0; i < n; i++)
  {
    const hz = Math.min(i, n - i) / (n * dt);
    const inside = hz >= low && hz <= high;
    const pass = kind === "Low-pass" ? hz <= low : kind === "High-pass" ? hz >= low :
      kind === "Band-pass" ? inside : !inside;
    if (!pass) { re[i] = 0; im[i] = 0; }
    else { im[i] = -im[i]; }
  }
  transform(re, im);
  return Array.from(re, v => v / n);
}

export interface PeakSettings
{
  count: number;
  threshold: number;
  excursion: number;
  order: "amplitude" | "frequency";
}

// Require a drop on both flanks between peaks. A plateau contributes one
// marker, at the lowest bin. Outside the displayed band there is no evidence
// for a drop, so only interior bins qualify.
export function findPeaks(bins: number[], settings: PeakSettings)
{
  const peaks: number[] = [];
  let floor = Infinity, top = 0, climbing = true;
  for (let i = 0; i < bins.length; i++)
  {
    const value = bins[i];
    if (!climbing)
    {
      floor = Math.min(floor, value);
      if (value <= floor || value - floor < settings.excursion) { continue; }
      climbing = true;
      top = i;
    }
    if (value > bins[top]) { top = i; }
    if (value < bins[top] && bins[top] - value >= settings.excursion)
    {
      if (top > 0 && bins[top] >= settings.threshold && bins[top] - floor >= settings.excursion)
      {
        peaks.push(top);
      }
      climbing = false;
      floor = value;
    }
    floor = Math.min(floor, value);
  }
  const ranked = peaks.sort((a, b) => bins[b] - bins[a]).slice(0, settings.count);
  return settings.order === "frequency" ? ranked.sort((a, b) => a - b) : ranked;
}
