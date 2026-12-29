import { memo, useLayoutEffect, useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import { xy } from "./geometry";
import { LegendGraphic } from "./LegendGraphic";
import type { Layout, Legend, LegendLayer } from "./types";
import "./legends.css";

export interface TextDraft { index: number | null; legend: Legend }
export type Visibility = Record<LegendLayer, boolean>;
export const allVisible: Visibility = { frontSilk: true, backSilk: true, frontAssembly: true, backAssembly: true };

export const labels: Record<LegendLayer, string> = {
  frontSilk: "Front silkscreen", backSilk: "Back silkscreen",
  frontAssembly: "Front assembly", backAssembly: "Back assembly",
};
export const textLayers = Object.keys(labels) as LegendLayer[];

interface EditProps
{
  layout: Layout;
  draft: TextDraft;
  error: string;
  busy: boolean;
  onPlace: (item: TextDraft) => void;
  onSave: (item: TextDraft) => void;
  onCancel: () => void;
}

export function LegendDialog({ layout, draft: { index, legend }, busy, error, onPlace, onSave, onCancel }: EditProps)
{
  const [text, setText] = useState(legend.text);
  const [layer, setLayer] = useState(legend.layer);
  const [height, setHeight] = useState(String(legend.height));
  const [angle, setAngle] = useState(String(legend.rotation));
  const [mirrored, setMirrored] = useState(legend.mirrored);
  const [exact, setExact] = useState(index !== null);
  const [x, setX] = useState(String(legend.at[0]));
  const [y, setY] = useState(String(legend.at[1]));
  const [submitted, setSubmitted] = useState(false);
  const rotation = Number(angle);
  const edit: Legend = { text, layer, at: [Number(x), Number(y)], height: Number(height), rotation, mirrored };
  const problem = [...text].length > 128 || /[\p{Cc}\p{Zl}\p{Zp}]/u.test(text) ? "Use a single line of up to 128 printable characters."
    : !(edit.height >= 0.1 && edit.height <= 100) ? "Text height must be between 0.1 and 100 mm."
      : !angle || !Number.isInteger(rotation) || rotation < 0 || rotation > 359 ? "Use a whole angle from 0 to 359 degrees."
        : exact && (!x || !y || Number(x) < 0 || Number(y) < 0 || Number(x) > layout.width || Number(y) > layout.height)
          ? "The center of the text must be on the board." : "";
  function submit()
  {
    if (exact) { setSubmitted(true); onSave({ index, legend: edit }); }
    else { onPlace({ index, legend: edit }); }
  }
  return <Dialog title={index === null ? "Add board text" : "Edit board text"} className="pcb-text-dialog" busy={busy}
    onCancel={onCancel} error={problem || (submitted ? error : "")} initialFocus='[aria-label="Text"]'
    onSubmit={submit} submitLabel={exact ? index === null ? "Add" : "Apply" : "Place on board"}
    submitDisabled={!text.trim() || !!problem} showHelp={false} helpAvailable={false}
    onKeyDown={event => { if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p") { event.preventDefault(); } }}>
    <label>Text<input aria-label="Text" value={text} placeholder="Board name, revision or label" spellCheck={false}
      onChange={event => setText(event.target.value)} /></label>
    <label>Layer<select value={layer} onChange={event =>
    {
      const next = event.target.value as LegendLayer;
      if (next.startsWith("back") !== layer.startsWith("back")) { setMirrored(next.startsWith("back")); }
      setLayer(next);
    }}>
      {textLayers.map(item => <option key={item} value={item}>{labels[item]}</option>)}
    </select></label>
    <div className="pcb-row">
      <label>Height (mm)<input type="number" step="any" min="0.1" max="100" value={height} onChange={event => setHeight(event.target.value)} /></label>
      <label>Rotation (°)<input type="number" min="0" max="359" value={angle} onChange={event => setAngle(event.target.value)} /></label>
    </div>
    <label className="pcb-text-check"><input type="checkbox" checked={mirrored} onChange={event => setMirrored(event.target.checked)} />Mirror text</label>
    <fieldset>
      <legend>Position</legend>
      <div className="pcb-row">
        <label className="pcb-text-check"><input type="radio" name="location" checked={!exact} onChange={() => setExact(false)} />Place with cursor</label>
        <label className="pcb-text-check"><input type="radio" name="location" checked={exact} onChange={() => setExact(true)} />Enter coordinates</label>
      </div>
      {exact ? <div className="pcb-row">
        <label>Center X (mm)<input type="number" min="0" max={layout.width} step="any" value={x} onChange={event => setX(event.target.value)} /></label>
        <label>Center Y (mm)<input type="number" min="0" max={layout.height} step="any" value={y} onChange={event => setY(event.target.value)} /></label>
      </div> : <small>Click the board to place the center on the grid. Esc cancels placement.</small>}
    </fieldset>
  </Dialog>;
}

interface Controls
{
  visible: Visibility;
  current?: number;
  placing?: TextDraft;
  select: (index?: number) => void;
  edit: (draft: TextDraft) => void;
}

interface InspectorProps extends Controls
{
  legends: Legend[];
  show: (layer: LegendLayer, checked: boolean) => void;
  remove: (index: number) => void;
  move: (draft: TextDraft) => void;
}

export function LegendInspector({ legends, visible, current, select, edit, move, remove, show }: InspectorProps)
{
  const legend = current === undefined ? undefined : legends[current];
  const section = useRef<HTMLElement>(null);
  useLayoutEffect(() =>
  {
    if (legend) { section.current?.scrollIntoView({ block: "nearest" }); }
  }, [legend]);
  return <section className="pcb-text-inspector" ref={section}>
    <h3>{legends.length ? <>Board text <span>{legends.length}</span></> : "Board layers"}</h3>
    <div className="pcb-text-layers" role="group" aria-label="Visible text layers">
      {textLayers.map(layer => <label key={layer}>
        <input type="checkbox" checked={visible[layer]} onChange={event => show(layer, event.target.checked)} />
        {labels[layer]}
      </label>)}
    </div>
    {!!legends.length && <select aria-label="Select board text" value={current ?? ""}
      onChange={event => select(event.target.value === "" ? undefined : Number(event.target.value))}>
      <option value="">Select board text…</option>
      {legends.map((item, index) => <option key={index} value={index}>{item.text} · {labels[item.layer]} · #{index + 1}</option>)}
    </select>}
    {current !== undefined && legend && <>
      <small>{xy(legend.at)} · {legend.height} mm · {legend.rotation}°{legend.mirrored && " · Mirrored"}</small>
      <div className="pcb-row">
        <button onClick={() => edit({ index: current, legend })}>Edit text…</button>
        <button onClick={() => move({ index: current, legend })}>Move text</button>
        <button onClick={() => remove(current)}>Delete</button>
      </div>
    </>}
  </section>;
}

export function LegendPlacement({ draft, edit, cancel }: {
  draft: TextDraft; edit: (draft: TextDraft) => void; cancel: () => void;
})
{
  const { legend } = draft;
  return <section className="pcb-text-placement">
    <h3>Place board text</h3>
    <p>{legend.text}</p>
    <small>{labels[legend.layer]} · {legend.height} mm · {legend.rotation}°{legend.mirrored && " · Mirrored"}</small>
    <small>Move the pointer over the board, then click to place the center on the grid.</small>
    <div className="pcb-row">
      <button onClick={() => edit(draft)}>Edit text…</button>
      <button onClick={cancel}>Cancel placement</button>
    </div>
  </section>;
}

export interface CanvasText extends Controls
{
  legends: Legend[];
  enabled: boolean;
}

export const LegendObjects = memo(function LegendObjects({ legends, visible, current, enabled, placing, select, edit }: CanvasText)
{
  return <g className="pcb-legend-list" pointerEvents={enabled ? "auto" : "none"}>
    {legends.map((legend, index) => visible[legend.layer] && placing?.index !== index &&
      <g key={index} data-legend={index} data-text-layer={legend.layer} data-active={current === index}
        onClick={event => { event.stopPropagation(); select(index); }}
        onDoubleClick={event => { event.stopPropagation(); edit({ index, legend }); }}>
        <title>{legend.text} · {labels[legend.layer]} · {xy(legend.at)}</title>
        <LegendGraphic legend={legend} />
      </g>)}
  </g>;
});
