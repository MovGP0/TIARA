import { useId, useState } from "react";
import { Rsx } from "../Rsx";
import { parseQuantity, quantity, readingText } from "../controls/units";
import {
  couplingActive, couplingCarrier, defaultCoupling,
  type Axis, type GeneratorLink, type GeneratorSettings, type Relation,
} from "../generatorTypes";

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
  const region = useId();
  const { coupling = defaultCoupling, track = "off", channels } = settings;
  const coupled = couplingActive(coupling);
  const tracking = track !== "off";
  const supported = channels.every(couplingCarrier);
  const active = axes.filter(axis => coupling[axis].enabled).map(axis => labels[axis]);
  return <Rsx view="WaveformLinks" snapshot={{ region, disabled, track, coupled, supported, active: active.join(", ") }} send={send}
    slots={{ relations: axes.map(axis => <RelationRow key={axis} axis={axis} settings={settings}
      disabled={tracking || (!supported && !coupling[axis].enabled)}
      update={relation => send({ couple: { axis, relation } })} />) }} />;
}
