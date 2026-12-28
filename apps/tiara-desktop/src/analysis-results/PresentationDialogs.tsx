import { useLayoutEffect, useRef, useState } from "react";
import "./curve-fields.css";
import { Dialog } from "../shared/Dialog";
import type { CurvePresentation, PlotPen, ResultDefaults } from "./presentation";
import { defaultMarkers, penChoices, vectorChoices, widthChoices } from "./presentation";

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


export function CurvePresentationDialog({ presentation, imported, colorIndex, count, onSubmit, analog, shiftEnabled, members, ...common }: Common & { analog: boolean; shiftEnabled: boolean; members?: string[]; presentation: CurvePresentation; imported: boolean; colorIndex: number; count: number; onSubmit: (value: CurvePresentation) => Promise<void> })
{
  const [draft, setDraft] = useState(() => structuredClone(presentation));
  const [busy, setBusy] = useState(false); const [error, setError] = useState("");
  function change(update: Partial<CurvePresentation>) { setDraft({ ...draft, ...update }); setError(""); }
  const markers = draft.markers ?? defaultMarkers;
  const bus = draft.bus;
  return <Dialog className="curve-properties" title="Curve properties" busy={busy} error={error} onCancel={common.onCancel} helpAvailable={common.helpAvailable}
    onHelp={() => { void common.onHelp().catch((reason) => setError(String(reason))); }} onSubmit={() =>
    {
      setBusy(true); setError(""); void onSubmit(draft).catch((reason) => setError(String(reason))).finally(() => setBusy(false));
    }}>
    <p className="presentation-hint">Apply the staged presentation to {count} selected {count === 1 ? "curve" : "curves"}.</p>
    <label className="dialog-field">Title<input value={draft.title} readOnly={imported} maxLength={1024} onChange={(event) => change({ title: event.target.value })} /></label>
    <PenFields pen={draft} colorIndex={colorIndex} onChange={change} />
    <label className="dialog-check"><input type="checkbox" checked={draft.visible} onChange={(event) => change({ visible: event.target.checked })} />Visible</label>
    {analog && <fieldset className="curve-extra"><legend>Markers</legend>
      <label className="dialog-field">Marker type<select value={markers.marker}
        onChange={event => change({ markers: { ...markers, marker: Number(event.target.value) } })}>
        {["None", "Circle", "Triangle", "Square", "Line", "Cross", "Plus"].map((shape, id) => <option value={id} key={shape}>{shape}</option>)}
      </select></label>
      <div className="marker-dimensions">
        <label className="dialog-field">Count<input type="number" aria-label="Marker count" min={1} max={2147483647} required
          defaultValue={markers.count} onChange={event => change({ markers: { ...markers, count: event.target.valueAsNumber } })} /></label>
        <label className="dialog-field">Size<input type="number" aria-label="Marker size" min={1} max={2147483647} required
          defaultValue={markers.size} onChange={event => change({ markers: { ...markers, size: event.target.valueAsNumber } })} /></label>
      </div>
      <label className="dialog-field">Shift<input type="number" step="any" disabled={!shiftEnabled} required defaultValue={draft.shift ?? 0}
        onChange={event => change({ shift: event.target.valueAsNumber })} /></label>
      <p className="presentation-hint">{shiftEnabled
        ? "Shift moves the curve along X for this session. Saved samples keep their original coordinates."
        : "This signal does not support horizontal shift."}</p>
    </fieldset>}
    {members && members.length > 0 && (bus ? <fieldset className="curve-extra"><legend>Bus members</legend>
      <label className="dialog-field">Numbers<select value={bus.numbers} onChange={event => change({ bus: { ...bus, numbers: Number(event.target.value) } })}>
        {["Binary", "Octal", "Decimal", "Hexadecimal"].map((name, id) => <option key={name} value={id}>{name}</option>)}
      </select></label>
      {bus.numbers === 2 && <p className="presentation-hint">Decimal shows 0 through 2,147,483,647. A question mark indicates an unknown or out-of-range value.</p>}
      <div className="bus-members">{members.map((name, i) => <label key={i} className="dialog-check"><input type="checkbox" checked={bus.checked[i]}
        onChange={event => change({ bus: { ...bus, checked: bus.checked.map((on, j) => i === j ? event.target.checked : on) } })} />{name}</label>).reverse()}</div>
      <p className="presentation-hint">{count > 1 && "Bus settings apply to the first selected lane. "}Clear every check to display all members.</p>
    </fieldset> : <p className="presentation-hint">This archive uses an unsupported bus selector. Its original settings will be preserved.</p>)}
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
