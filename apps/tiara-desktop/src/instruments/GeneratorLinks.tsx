import { useId, useState } from "react";
import { PanelKey } from "./controls/PanelControls";
import { parseQuantity, quantity, readingText } from "./controls/units";
import {
  couplingActive, couplingCarrier, defaultCoupling,
  type Axis, type GeneratorLink, type GeneratorSettings, type Relation, type Track,
} from "./generatorTypes";

const axes = ["frequency", "amplitude", "phase"] as const;
const labels = { frequency: "Frequency", amplitude: "Amplitude", phase: "Phase" };
const units = { frequency: "Hz", amplitude: "V", phase: "°" };
const values = { frequency: "frequencyHz", amplitude: "amplitudeVpp", phase: "phaseDegrees" } as const;

function RelationRow({ axis, settings, disabled, update }: {
  axis: Axis; settings: GeneratorSettings; disabled: boolean; update: (relation: Relation) => void;
})
{
  const [draft, setDraft] = useState<string>();
  const error = useId();
  const relation = (settings.coupling ?? defaultCoupling)[axis];
  const { enabled, kind, value } = relation;
  const ratio = kind === "ratio";
  const label = labels[axis];
  const unit = ratio ? "" : units[axis];
  const shown = quantity(value, unit, 8);
  const number = draft === undefined ? value : parseQuantity(draft, unit);
  const invalid = number === undefined || (ratio && number <= 0);
  const [a, b] = settings.channels.map(wave => readingText(wave[values[axis]], axis === "amplitude" ? "Vpp" : units[axis]));
  function commit()
  {
    if (invalid || draft === undefined || disabled || enabled) { return; }
    setDraft(undefined);
    if (number !== value && number !== parseQuantity(shown, unit)) { update({ ...relation, value: number }); }
  }
  return <div className="gen-relation" data-active={enabled}>
    <label>
      <input type="checkbox" aria-label={"Couple " + axis} checked={enabled} disabled={disabled || invalid}
        onChange={event => update({ ...relation, enabled: event.target.checked })} />
      {label}
    </label>
    <select aria-label={label + " relation"} disabled={disabled || enabled} value={kind} onChange={event =>
    {
      setDraft(undefined);
      const kind = event.target.value as Relation["kind"];
      update({ enabled: false, kind, value: kind === "ratio" ? 1 : 0 });
    }}>
      <option value="deviation">Deviation</option><option value="ratio">Ratio</option>
    </select>
    <input type="text" spellCheck={false} aria-label={label + " " + kind} disabled={disabled || enabled}
      aria-invalid={invalid} aria-describedby={invalid ? error : undefined} value={draft ?? shown}
      title={quantity(value, unit)} onInput={event => setDraft(event.currentTarget.value)}
      onFocus={event => event.currentTarget.select()} onBlur={commit} onKeyDown={event =>
      {
        if (event.key === "Escape") { setDraft(undefined); }
        else if (event.key === "Enter") { commit(); }
        else { return; }
        event.preventDefault();
        event.stopPropagation();
      }} />
    {invalid && <small id={error} role="alert">{ratio ? "Enter a ratio greater than zero." :
      "Enter a signed value in " + unit + "."}</small>}
    {enabled && <small>CH1 {a} · CH2 {b}</small>}
  </div>;
}

export function GeneratorLinks({ settings, send, disabled }: {
  settings: GeneratorSettings; send: (control: GeneratorLink) => void; disabled: boolean;
})
{
  const [open, setOpen] = useState(false);
  const region = useId();
  const { coupling = defaultCoupling, track = "off", channels } = settings;
  const coupled = couplingActive(coupling);
  const tracking = track !== "off";
  const supported = channels.every(couplingCarrier);
  const active = axes.filter(axis => coupling[axis].enabled).map(axis => labels[axis]);
  return <div className="gen-links">
    <div className="gen-link-summary">
      <button type="button" className="vi-key" aria-expanded={open} aria-controls={region} onClick={() => setOpen(!open)}>
        <span aria-hidden="true">{open ? "▾" : "▸"}</span> Channel links
      </button>
      <output aria-label="Channel relationship" data-active={coupled || tracking}>
        {coupled ? "Coupled · " + active.join(", ") : track === "normal" ? "Track · CH2 follows CH1" :
          track === "invert" ? "Track · CH2 inverted" : "Independent"}
      </output>
    </div>
    <fieldset id={region} hidden={!open} disabled={disabled} aria-label="Channel links">
      <div className="gen-link-actions">
        <label>Track<select value={track} disabled={coupled}
          onChange={event => send({ track: event.target.value as Track })}>
          <option value="off">Off</option><option value="normal">Normal</option><option value="invert">Invert</option>
        </select></label>
        <PanelKey disabled={coupled || tracking} onPress={() => send({ copy: { from: 1 } })}>Copy CH1 to CH2</PanelKey>
        <PanelKey disabled={coupled || tracking} onPress={() => send({ copy: { from: 2 } })}>Copy CH2 to CH1</PanelKey>
      </div>
      {axes.map(axis => <RelationRow key={axis} axis={axis} settings={settings}
        disabled={tracking || (!supported && !coupling[axis].enabled)}
        update={relation => send({ couple: { axis, relation } })} />)}
      <small>{tracking ? "CH1 controls both signals. Each output switch and lead remains independent." :
        !supported ? "Coupling needs continuous sine, square, ramp or frequency-clocked arbitrary signals on both channels." :
        "Set CH2 = CH1 + deviation or CH1 × ratio, then check the axis. Edit either channel to adjust both."}</small>
    </fieldset>
  </div>;
}
