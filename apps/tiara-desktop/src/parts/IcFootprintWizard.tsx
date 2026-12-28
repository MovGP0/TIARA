import { useEffect, useRef, useState } from "react";
import { partsLibrary } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { FootprintPreview } from "./FootprintPreview";
import { convert, defaultName, families, pattern, preset, validate } from "./icFootprint";
import type { Family, Field, IcSpec, Shape, Unit } from "./icFootprint";
import type { FootprintDraft } from "./types";
import "./ic-footprint.css";

type Props = { onCancel: () => void; onCreated: (result: { id: number; path: string }) => void };
type Preview = { spec: IcSpec; draft?: FootprintDraft; error?: string };
const shapes: Record<Shape,string> = {
  round:"Round", square:"Square", octagon:"Octagon", rect:"Rectangle", roundRect:"Rounded rectangle",
};

function useIcPreview(spec: IcSpec): Preview | undefined
{
  const [preview,setPreview] = useState<Preview>();
  const error = validate(spec);
  useEffect(() =>
  {
    if (error) { return; }
    let current = true;
    const timer = setTimeout(() =>
    {
      void partsLibrary.previewIcFootprint(spec).then(draft =>
      {
        if (current) { setPreview({spec,draft}); }
      }).catch(why => { if (current) { setPreview({spec,error:String(why)}); } });
    }, 140);
    return () => { current = false; clearTimeout(timer); };
  },[spec,error]);
  if (error) { return {spec,error}; }
  return preview?.spec === spec ? preview : undefined;
}

export function IcFootprintWizard({onCancel,onCreated}: Props)
{
  const [spec,setSpec] = useState(() => preset("DIP","mm"));
  const [error,setError] = useState("");
  const [saving,setSaving] = useState(false);
  const lock = useRef(false);
  const preview = useIcPreview(spec);
  const {family,unit} = spec;
  const {through,grid,dual,quad,staggered} = pattern(family);
  const linear = family === "SIP" || family === "ZIP";
  const paired = spec.shape !== "rect" && spec.shape !== "roundRect";
  const options: Shape[] = through ? ["round","square","octagon"] : ["round","rect","roundRect"];

  function update(patch: Partial<IcSpec>)
  {
    const next = { ...spec, ...patch };
    if (patch.name === undefined && spec.name === defaultName(spec)) { next.name = defaultName(next); }
    setSpec(next);
    setError("");
  }
  function changeFamily(next: Family)
  {
    const value = preset(next,unit);
    if (spec.name !== defaultName(spec)) { value.name = spec.name; }
    update(value);
  }
  function dimension(key: Field, label: string)
  {
    const count = key === "rows" || key === "columns";
    return <label key={key}>{label}
      <input type="number" step={count ? 1 : "any"} inputMode={count ? "numeric" : "decimal"}
        value={Number.isFinite(spec[key]) ? spec[key] : ""} onChange={event =>
        {
          const value = event.currentTarget.valueAsNumber;
          if (key === "padWidth" && paired) { update({padWidth:value,padLength:value}); }
          else { update({[key]:value}); }
        }} />
    </label>;
  }
  async function create()
  {
    if (lock.current || !preview?.draft) { return; }
    lock.current = true;
    setSaving(true);
    setError("");
    try
    {
      const result = await partsLibrary.createIcFootprint(spec);
      if (result) { onCreated(result); }
    }
    catch (why) { setError(String(why)); }
    finally { lock.current = false; setSaving(false); }
  }
  return <Dialog title="IC Footprint Wizard" className="ic-wizard" showHelp={false} helpAvailable={false}
    busy={saving} submitDisabled={!preview?.draft} error={error} submitLabel="Save footprint…"
    onSubmit={() => void create()} onCancel={onCancel}
    onKeyDown={event => { if (event.key === "Enter" && event.target instanceof HTMLInputElement) { event.preventDefault(); } }}>
    <div className="ic-top">
      <label>Package family
        <select value={family} onChange={event => changeFamily(event.target.value as Family)}>
          {[true,false].map(group => <optgroup key={String(group)} label={group ? "Through-hole" : "Surface-mount"}>
            {(Object.keys(families) as Family[]).filter(key => pattern(key).through === group)
              .map(key => <option key={key} value={key}>{families[key]}</option>)}
          </optgroup>)}
        </select>
      </label>
      <label>Footprint name<input value={spec.name} autoComplete="off" spellCheck={false}
        onChange={event => update({name:event.target.value})} /></label>
      <label>Units<select value={unit} onChange={event => update(convert(spec,event.target.value as Unit))}>
        <option value="mm">mm</option><option value="mil">mil</option>
      </select></label>
      <button type="button" onClick={() => update(preset(family,unit))}>Reset preset</button>
    </div>
    <div className="ic-grid">
      <div className="ic-inputs">
        <fieldset>
          <legend>Body · {unit}</legend>
          <div className="ic-fields">
            {dimension("bodyWidth","Body width")}
            {dimension("bodyLength","Body length")}
            {dimension("height","Height")}
            {dimension("mark",dual ? "Notch radius" : "Corner clip")}
          </div>
          <p>Set the {dual ? "notch radius" : "corner clip"} to zero to omit the orientation mark.</p>
        </fieldset>
        <fieldset>
          <legend>Pad layout · {unit}</legend>
          <div className="ic-fields">
            {!dual && dimension("columns",linear ? "Total pins" : quad ? "Pins top / bottom" : "Columns")}
            {!linear && dimension("rows",dual ? "Pins per side" : quad ? "Pins left / right" : "Rows")}
            {dimension("pitchX",dual ? "Row spacing" : family === "ZIP" ? "Sequential pitch" : "Pitch X")}
            {family !== "SIP" && dimension("pitchY",dual ? "Pin pitch" : family === "ZIP" ? "Row spacing" : "Pitch Y")}
            {quad && dimension("spanX","Span X")}
            {quad && dimension("spanY","Span Y")}
            {grid && <label>Numbering
              <select value={spec.numbering} onChange={event => update({
                numbering:event.target.value as IcSpec["numbering"], clockwise:false,
              })}>
                <option value="grid">Grid (A1)</option><option value="numeric">Numeric</option>
              </select>
            </label>}
            {spec.numbering === "numeric" && <label>Direction
              <select value={spec.clockwise ? "reverse" : "normal"} onChange={event => update({clockwise:event.target.value === "reverse"})}>
                <option value="normal">{linear ? "Left to right" : grid ? "Down columns" : "Counterclockwise"}</option>
                <option value="reverse">{linear ? "Right to left" : grid ? "Across rows" : "Clockwise"}</option>
              </select>
            </label>}
          </div>
          {quad && <p>Spans are measured between opposite pad centres.</p>}
          {staggered && <p>Every other grid position is populated, starting at the upper left.</p>}
          {spec.numbering === "grid" && <p>Rows skip I, O, Q, S, X and Z. A1 is at the upper left.</p>}
        </fieldset>
        <fieldset>
          <legend>{through ? "Pads and holes" : "Pads"} · {unit}</legend>
          <div className="ic-fields">
            <label>Pad shape
              <select value={spec.shape} onChange={event =>
              {
                const shape = event.target.value as Shape;
                update({shape,padLength: shape === "rect" || shape === "roundRect" ? spec.padLength : spec.padWidth});
              }}>{options.map(shape => <option key={shape} value={shape}>{shapes[shape]}</option>)}</select>
            </label>
            {dimension("padWidth",spec.shape === "round" ? "Pad diameter" : paired ? "Pad size" : "Pad width")}
            {!paired && dimension("padLength","Pad length")}
            {through && dimension("drillWidth","Drill width")}
            {through && dimension("drillLength","Drill length")}
          </div>
          {through && <p>Use equal drill dimensions for a round hole, unequal for a slot.</p>}
          {quad && !paired && <p>Top and bottom pads rotate 90° from the side pads.</p>}
        </fieldset>
      </div>
      <section className="ic-preview" aria-label="Footprint preview">
        <div className="ic-summary">
          <strong>{through ? "Through-hole" : "Surface-mount"}</strong>
          <span role="status">{preview?.draft ? preview.draft.footprint.pads.length + " pads" : preview ? "Check dimensions" : "Updating…"}</span>
        </div>
        {preview?.draft ? <FootprintPreview {...preview.draft} defaultNumbers fitSmdNumbers />
          : <div className="ic-placeholder">{preview?.error && <p role="alert">{preview.error}</p>}</div>}
        <p>Preview coordinates are in mm. Check all dimensions against the component drawing before fabrication.</p>
        <p>Save creates a new KiCad .kicad_mod file and opens it in the Library manager for editing.</p>
      </section>
    </div>
  </Dialog>;
}
