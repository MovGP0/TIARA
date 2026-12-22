import { useLayoutEffect, useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { CurvePresentation, PlotPen, ResultDefaults } from "./presentation";
import { penChoices, vectorChoices, widthChoices } from "./presentation";

interface Common { helpAvailable: boolean; onHelp: () => Promise<void>; onCancel: () => void }

export function DefaultPresentationDialog({ kind, defaults, onSubmit, ...common }: Common & { kind: "width" | "vectorStyle"; defaults: ResultDefaults; onSubmit: (value: number) => Promise<void> })
{
  const [value, setValue] = useState(kind === "width" ? defaults.curveWidth : defaults.vectorStyle);
  const [busy, setBusy] = useState(false); const [error, setError] = useState("");
  const title = kind === "width" ? "Default curve width" : "Vector label style";
  const options = kind === "width" ? widthChoices : vectorChoices;
  return <Dialog title={title} busy={busy} error={error} onCancel={common.onCancel} helpAvailable={common.helpAvailable} initialFocus='input[type="radio"]:checked'
    onHelp={() => { void common.onHelp().catch((reason) => setError(String(reason))); }} onSubmit={() =>
    {
      setBusy(true); setError(""); void onSubmit(value).catch((reason) => setError(String(reason))).finally(() => setBusy(false));
    }}>
    <p className="presentation-hint">This default applies to new {kind === "width" ? "curves" : "vector labels"}. Existing results keep their presentation.</p>
    <fieldset className="dialog-options"><legend>{title}</legend>{options.map((label, index) =>
    {
      const option = index + (kind === "width" ? 0 : 1);
      return <label key={index}><input type="radio" name="result-default" checked={value === option} onChange={() => { setValue(option); setError(""); }} />{label}</label>;
    })}</fieldset>
  </Dialog>;
}

export function CurvePresentationDialog({ presentation, imported, colorIndex, count, onSubmit, ...common }: Common & { presentation: CurvePresentation; imported: boolean; colorIndex: number; count: number; onSubmit: (value: CurvePresentation) => Promise<void> })
{
  const [draft, setDraft] = useState(() => structuredClone(presentation));
  const [busy, setBusy] = useState(false); const [error, setError] = useState("");
  function change(update: Partial<CurvePresentation>) { setDraft({ ...draft, ...update }); setError(""); }
  return <Dialog title="Curve properties" busy={busy} error={error} onCancel={common.onCancel} helpAvailable={common.helpAvailable}
    onHelp={() => { void common.onHelp().catch((reason) => setError(String(reason))); }} onSubmit={() =>
    {
      setBusy(true); setError(""); void onSubmit(draft).catch((reason) => setError(String(reason))).finally(() => setBusy(false));
    }}>
    <p className="presentation-hint">Apply the staged presentation to {count} selected {count === 1 ? "curve" : "curves"}.</p>
    <label className="dialog-field">Title<input value={draft.title} readOnly={imported} maxLength={1024} onChange={(event) => change({ title: event.target.value })} /></label>
    <PenFields pen={draft} colorIndex={colorIndex} onChange={change} />
    <label className="dialog-check"><input type="checkbox" checked={draft.visible} onChange={(event) => change({ visible: event.target.checked })} />Visible</label>
    <label className="dialog-field" title="Range-offset geometry is not connected for solver-table curves">Range offset<input disabled value={draft.rangeOffset ?? ""} /></label>
    <label className="dialog-field" title="Channel binding is not connected for solver-table curves">Selected channels<input disabled value={draft.selectedChannels.join(", ")} /></label>
  </Dialog>;
}

export function PenFields({ pen, colorIndex, onChange }: { pen: PlotPen; colorIndex: number; onChange: (change: Partial<PlotPen>) => void })
{
  const probe = useRef<HTMLSpanElement>(null);
  const [themeColor, setThemeColor] = useState("#000000");
  useLayoutEffect(() =>
  {
    const color = probe.current && getComputedStyle(probe.current).color;
    const channels = color?.match(/\d+/g)?.slice(0, 3).map(Number);
    if (channels?.length === 3) { setThemeColor(`#${channels.map((value) => value.toString(16).padStart(2, "0")).join("")}`); }
  }, [colorIndex]);
  return <>
    <span hidden ref={probe} className={`color-${colorIndex % 8}`} />
    <label className="dialog-check"><input type="checkbox" checked={pen.color === null} onChange={(event) => onChange({ color: event.target.checked ? null : themeColor })} />Use theme color</label>
    <label className="dialog-field">Color<input type="color" value={pen.color ?? themeColor} disabled={pen.color === null} onChange={(event) => onChange({ color: event.target.value })} /></label>
    <label className="dialog-field">Line style<select aria-label="Line style" value={pen.lineStyle} onChange={(event) => onChange({ lineStyle: event.target.value as PlotPen["lineStyle"] })}>{penChoices.map(([style, label]) => <option key={style} value={style}>{label}</option>)}</select></label>
    <label className="dialog-field">Line width<select aria-label="Line width" value={pen.lineWidth} onChange={(event) => onChange({ lineWidth: Number(event.target.value) })}>{widthChoices.map((label, index) => <option key={index} value={index}>{label}</option>)}</select></label>
  </>;
}
