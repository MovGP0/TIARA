import { Rsx } from "./Rsx";
import { useState } from "react";
import { findPeaks } from "./scopeSpectrum";
import { readingText } from "./controls/units";
import { path, type Curve, type Result } from "./scopeView";

export function ScopeSpectrum({ curve, result, color }: { curve: Curve; result: Result; color: string })
{
  const [picked, select] = useState<number>();
  if (!result.spectrum) { return null; }
  const { amplitudes, spacing } = result.spectrum;
  const end = curve.stop || (amplitudes.length - 1) * spacing;
  const start = Math.ceil(curve.start / spacing);
  const bins = amplitudes.slice(start, Math.floor(end / spacing + 1e-8) + 1);
  if (!bins.length) { return <Rsx view="ScopeSpectrum" snapshot={null} />; }
  const unit = curve.log ? "dB" : result.unit;
  const magnitude = (value: number) => curve.log ? 20 * Math.log10(Math.max(value, 1e-15)) : value;
  const peak = bins.reduce((i, v, j) => v > bins[i] ? j : i, 0);
  const peaks = curve.peaks.count ? findPeaks(bins, curve.peaks) : [];
  const marker = picked != null && peaks.includes(picked) ? picked : peaks[0] ?? peak;
  const high = magnitude(bins[peak] || 1), low = curve.log ? high - 120 : 0;
  const x = (bin: number) => 1000 * (spacing * bin - curve.start) / (end - curve.start);
  const y = (v: number) => 190 - 180 * (magnitude(v) - low) / (high - low);
  const reading = (i: number) => readingText((start + i) * spacing, "Hz") + " · " + readingText(magnitude(bins[i]), unit);
  type SpectrumCommand = { Select: number };
  return <Rsx view="ScopeSpectrum" send={(command: SpectrumCommand) => select(command.Select)} snapshot={{
    color, label: curve.label, spacing: readingText(spacing, "Hz"), peak: reading(marker),
    trace: path(bins.length, i => x(start + i), i => y(bins[i])), x: x(start + marker), y: y(bins[marker]),
    start: readingText(curve.start, "Hz"), range: readingText(low, unit) + " … " + readingText(high, unit),
    end: readingText(end, "Hz"),
    peaks: curve.peaks.count > 0 ? peaks.map(bin => ({ bin, selected: marker === bin, text: reading(bin) })) : null,
  }} />;
}
