import { useLayoutEffect, useRef, useState } from "react";
import * as bridge from "../bridge";
import { Dialog } from "../shared/Dialog";
import type { DigitalLane } from "../analysis";
import type { AxisFont, AxisKey, AxisPresentation } from "./axes";
import { fontColor, fontColorChannels } from "./axes";
import { amplitudeTitle } from "./amplitude";

export function FontFields({ label, font, onChange, onPick }: { label: string; font: AxisFont; onChange: (font: AxisFont) => void; onPick: (font: AxisFont, themeColor: string, source: HTMLButtonElement) => Promise<void> })
{
  const color = fontColorChannels(font.color);
  return <fieldset className="axis-font-fields"><legend>{label} font</legend>
    <button type="button" aria-label={`Choose ${label.toLowerCase()} font`} onClick={(event) =>
    {
      const source = event.currentTarget;
      void onPick(font, getComputedStyle(source).getPropertyValue("--muted").trim(), source);
    }}>Font…</button>
    <label className="dialog-field">Family<input aria-label={`${label} font family`} value={font.family} maxLength={256} onChange={(event) => onChange({ ...font, family: event.target.value })} /></label>
    <label className="dialog-field">Size (pt)<input aria-label={`${label} font size`} type="number" min="1" max="144" value={font.sizePoints} onChange={(event) => onChange({ ...font, sizePoints: Number(event.target.value) })} /></label>
    {(["bold", "italic", "underline", "strikeout"] as const).map((style) => <label className="dialog-check" key={style}><input type="checkbox" aria-label={`${label} font ${style}`} checked={font[style]} onChange={(event) => onChange({ ...font, [style]: event.target.checked })} />{style}</label>)}
    <label className="dialog-check"><input aria-label={`${label} font theme color`} type="checkbox" checked={font.color === null} onChange={(event) => onChange({ ...font, color: event.target.checked ? null : "#ffffff" })} />Use theme color</label>
    <label className="dialog-field">Color<input aria-label={`${label} font color`} type="color" disabled={font.color === null} value={color.rgb} onChange={(event) => onChange({ ...font, color: fontColor(event.target.value, color.alpha) })} /></label>
    <label className="dialog-field">Opacity ({color.alpha}/255)<input aria-label={`${label} font opacity`} type="range" min="0" max="255" step="1" disabled={font.color === null} value={color.alpha} title="0 is transparent. 255 is opaque." onChange={(event) => onChange({ ...font, color: fontColor(color.rgb, Number(event.target.value)) })} /></label>
  </fieldset>;
}

export function AxisDialog({ axis, lane, presentation, imported, amplitudeLimits, helpAvailable, onHelp, onCancel, onSubmit }: {
  axis: AxisKey; lane?: DigitalLane; presentation: AxisPresentation; imported: boolean; helpAvailable: boolean;
  amplitudeLimits?: (scale: AxisPresentation["scale"]) => [number, number];
  onHelp: () => Promise<void>; onCancel: () => void; onSubmit: (value: AxisPresentation) => Promise<void>;
})
{
  const [draft, setDraft] = useState(() => structuredClone(presentation));
  const [lower, setLower] = useState(String(presentation.lower)); const [upper, setUpper] = useState(String(presentation.upper));
  const [factor, setFactor] = useState(String(presentation.divideByFactor));
  const [busy, setBusy] = useState(false); const [error, setError] = useState("");
  const running = useRef(false);
  const editedTitle = useRef(false);
  const pickerFocus = useRef<HTMLButtonElement | null>(null);
  useLayoutEffect(() =>
  {
    if (!busy && pickerFocus.current)
    {
      if (pickerFocus.current.isConnected) { pickerFocus.current.focus(); }
      pickerFocus.current = null;
    }
  }, [busy]);
  function change(update: Partial<AxisPresentation>) { setDraft((current) => ({ ...current, ...update })); setError(""); }
  function changeScale(scale: AxisPresentation["scale"])
  {
    if (!amplitudeLimits) { change({ scale }); return; }
    // dB limits can be negative, and a linear zero cannot be a log bound.
    // Offer a fresh range in the target units, then allow manual adjustment.
    const original = scale === presentation.scale;
    const limits = original ? [presentation.lower, presentation.upper] : amplitudeLimits(scale);
    setLower(String(limits[0])); setUpper(String(limits[1]));
    const title = original || (scale !== "decibels" && presentation.scale !== "decibels")
      ? presentation.title : amplitudeTitle(presentation.title, scale);
    change({ scale, title: editedTitle.current ? draft.title : title });
  }
  async function pick(font: AxisFont, themeColor: string, source: HTMLButtonElement, apply: (font: AxisFont) => void)
  {
    if (running.current) { return; }
    running.current = true; pickerFocus.current = source; setBusy(true); setError("");
    try
    {
      const selected = await bridge.chooseAxisFont(font, themeColor);
      if (selected) { apply(selected); }
    }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }
  const fonts = <div className="axis-fonts">
    <FontFields label={lane ? "Caption" : "Title"} font={draft.axisFont} onChange={(font) => change({ axisFont: font })}
      onPick={(font, theme, source) => pick(font, theme, source, (selected) => change({ axisFont: selected }))} />
    <FontFields label={lane ? "State" : "Number"} font={draft.numberFont} onChange={(font) => change({ numberFont: font })}
      onPick={(font, theme, source) => pick(font, theme, source, (selected) => change({ numberFont: selected }))} />
  </div>;
  return <Dialog title={lane ? "Digital lane axis properties" : `${axis.toUpperCase()} axis properties`}
    busy={busy} error={error} helpAvailable={helpAvailable} onCancel={onCancel} submitDisabled={lane?.sharedAxis}
    onHelp={() => { void onHelp().catch((reason) => setError(String(reason))); }} onSubmit={() =>
    {
      if (running.current) { return; }
      const limits = [lower, upper, factor].map((text) => text.trim() ? Number(text) : NaN);
      if (!limits.every(Number.isFinite)) { setError("Axis limits and division factor must be finite numbers."); return; }
      const candidate = { ...draft, lower: limits[0], upper: limits[1], divideByFactor: limits[2] };
      if (imported && JSON.stringify(candidate) === JSON.stringify(presentation)) { onCancel(); return; }
      running.current = true; setBusy(true); setError("");
      void onSubmit(candidate).catch((reason) => setError(String(reason))).finally(() => { running.current = false; setBusy(false); });
    }}>
    {lane ? <>
      <p className="presentation-hint">Source signal <strong>{lane.sourceName || lane.name}</strong>.
        {lane.sharedAxis ? " This axis is shared and can only be viewed." : " Leave the caption empty to display the signal name."}</p>
      <fieldset className="digital-lane-fields" disabled={lane.sharedAxis}>
        <label className="dialog-field">Caption<input value={draft.title} maxLength={1024}
          onChange={event => change({ title: event.target.value })} /></label>
        {fonts}
      </fieldset>
      <p className="presentation-hint">The state font applies to bus values and special logic states. Formatting keeps all recorded transitions.</p>
    </> : <>
    <label className="dialog-field">Title<input value={draft.title} maxLength={1024} onChange={(event) => { editedTitle.current = true; change({ title: event.target.value }); }} /></label>
    <label className="dialog-check"><input type="checkbox" checked={draft.manualScale} onChange={(event) => change({ manualScale: event.target.checked })} />Manual scale</label>
    <label className="dialog-field">Lower limit<input value={lower} onChange={(event) => { setLower(event.target.value); setError(""); }} /></label>
    <label className="dialog-field">Upper limit<input value={upper} onChange={(event) => { setUpper(event.target.value); setError(""); }} /></label>
    <label className="dialog-field">Scale<select aria-label="Scale" value={draft.scale} disabled={draft.scale === "decibels" && !amplitudeLimits}
      onChange={event => changeScale(event.target.value as AxisPresentation["scale"])}>
      <option value="linear">Linear</option><option value="logarithmic">Logarithmic</option>
      {(amplitudeLimits || draft.scale === "decibels") && <option value="decibels">Decibels (dB)</option>}
    </select></label>
    {draft.scale === "decibels" && <p className="presentation-hint">{amplitudeLimits
      ? "Limits are in dB. Zero magnitude leaves a gap. Linear scale restores the original magnitudes."
      : "This saved scale requires AC magnitude samples on every curve sharing the axis to change units."}</p>}
    <label className="dialog-field">Divisions<input type="number" min="1" max="20" value={draft.divisions} onChange={(event) => change({ divisions: Number(event.target.value) })} /></label>
    <label className="dialog-field">Precision<input type="number" min={draft.numberFormat === "general" ? 1 : 0} max="15" value={draft.precision} onChange={(event) => change({ precision: Number(event.target.value) })} /></label>
    <label className="dialog-field">Number format<select aria-label="Number format" value={draft.numberFormat} onChange={(event) => change({ numberFormat: event.target.value as AxisPresentation["numberFormat"] })}>
      {imported ? <><option value="decimal">Decimal</option><option value="engineering">Engineering</option><option value="archiveScientific">Scientific</option></>
        : <><option value="general">General</option><option value="fixed">Fixed</option><option value="scientific">Scientific</option></>}
    </select></label>
    <label className="dialog-field">Divide labels by<input value={factor} onChange={(event) => { setFactor(event.target.value); setError(""); }} /></label>
    <p className="presentation-hint">{imported && "Use 0 for automatic division. "}Without Manual scale, limits follow the data. The table keeps all source values.</p>
    {fonts}
    </>}
  </Dialog>;
}
