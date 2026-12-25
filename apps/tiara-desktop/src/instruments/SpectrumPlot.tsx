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
  if (!bins.length) { return <small>No frequency bins in range</small>; }
  const unit = curve.log ? "dB" : result.unit;
  const magnitude = (value: number) => curve.log ? 20 * Math.log10(Math.max(value, 1e-15)) : value;
  const peak = bins.reduce((i, v, j) => v > bins[i] ? j : i, 0);
  const peaks = curve.peaks.count ? findPeaks(bins, curve.peaks) : [];
  const marker = picked != null && peaks.includes(picked) ? picked : peaks[0] ?? peak;
  const high = magnitude(bins[peak] || 1), low = curve.log ? high - 120 : 0;
  const x = (bin: number) => 1000 * (spacing * bin - curve.start) / (end - curve.start);
  const y = (v: number) => 190 - 180 * (magnitude(v) - low) / (high - low);
  return <section className="scope-spectrum" style={{ color }}>
    <div className="scope-info">
      <strong style={{ color }}>{curve.label} · FFT</strong>
      <span>Δf {readingText(spacing, "Hz")}</span>
      <span>Peak {readingText((start + marker) * spacing, "Hz")} · {readingText(magnitude(bins[marker]), unit)}</span>
    </div>
    <svg viewBox="0 0 1000 200" preserveAspectRatio="none" role="img" aria-label={curve.label + " frequency spectrum"}>
      <path d="M0 10h1000M0 100h1000M0 190h1000M250 0v200M500 0v200M750 0v200" stroke="#344754" />
      <path d={path(bins.length, i => x(start + i), i => y(bins[i]))} stroke="currentColor" fill="none" />
      <path d={"M" + x(start + marker) + " 0v200"} stroke="currentColor" strokeDasharray="3 5" />
      <circle cx={x(start + marker)} cy={y(bins[marker])} r={5} fill="currentColor" />
    </svg>
    <div className="scope-info" style={{ justifyContent: "space-between" }}>
      <span>{readingText(curve.start, "Hz")}</span>
      <span>{readingText(low, unit)} … {readingText(high, unit)}</span>
      <span>{readingText(end, "Hz")}</span>
    </div>
    {curve.peaks.count > 0 && <div className="scope-tabs" role="group" aria-label="Spectrum peaks">
      {!peaks.length && <small>No interior peaks meet the criteria</small>}
      {peaks.map(i => <button type="button" key={i} aria-pressed={marker === i} onClick={() => select(i)}>
        {readingText((start + i) * spacing, "Hz")} · {readingText(magnitude(bins[i]), unit)}
      </button>)}
    </div>}
  </section>;
}
