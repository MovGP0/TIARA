import { useId, useState } from "react";
import { helpPhasorVector } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { PenFields } from "./PresentationDialogs";
import type { PhasorHead, VectorArc, VectorStyle } from "./phasorGeometry";

const heads: readonly [PhasorHead, string][] = [["voltage", "Voltage"], ["current", "Current"], ["impedance", "Impedance"], ["power", "Power"], ["none", "None"]];

export function PhasorPropertiesDialog({ index, presentation, names, helpAvailable, onSubmit, onCancel }: {
  index: number;
  presentation: VectorStyle;
  names: readonly string[];
  helpAvailable: boolean;
  onSubmit: (value: VectorStyle) => void;
  onCancel: () => void;
})
{
  const group = useId();
  const [draft, setDraft] = useState(presentation);
  const [target, setTarget] = useState(presentation.arc.target ?? -1);
  const [sweep, setSweep] = useState(presentation.arc.sweep);
  const [radius, setRadius] = useState(String(presentation.arc.radius));
  const [error, setError] = useState("");

  function apply()
  {
    const pixels = Number(radius);
    if (!/^\d+$/.test(radius.trim()) || pixels <= 0 || pixels > 0x7fff_ffff)
    {
      setError("Enter a positive whole number of pixels for the arc radius.");
      return;
    }
    onSubmit({ ...draft, arc: { target: target === -1 ? null : target, sweep, radius: pixels } });
  }
  return <Dialog title="Vector properties" busy={false} error={error} helpAvailable={helpAvailable}
    onCancel={onCancel} onHelp={() => { void helpPhasorVector().catch((reason) => setError(String(reason))); }} onSubmit={apply}>
    <label className="dialog-field">Name<input maxLength={1024} value={draft.name} onChange={(event) => setDraft({ ...draft, name: event.target.value })} /></label>
    <fieldset className="dialog-options"><legend>Pen</legend>
      <PenFields pen={draft} colorIndex={index} onChange={(change) => setDraft({ ...draft, ...change })} />
    </fieldset>
    <fieldset className="dialog-options"><legend>Vector head</legend>
      {heads.map(([head, label]) => <label key={head}><input type="radio" name={group} checked={draft.head === head} onChange={() => setDraft({ ...draft, head })} />{label}</label>)}
    </fieldset>
    <fieldset className="dialog-options"><legend>Arc</legend>
      <label className="dialog-field">Draw to<select value={target} onChange={(event) => { setTarget(Number(event.target.value)); setError(""); }}>
        <option value={-1}>None</option>
        {names.map((name, other) => other !== index && <option key={other} value={other}>{name || `Vector ${other + 1}`}</option>)}
      </select></label>
      <label className="dialog-field">Which<select value={sweep} onChange={(event) => setSweep(event.target.value as VectorArc["sweep"])}>
        <option value="smaller">Smaller</option><option value="bigger">Bigger</option>
      </select></label>
      <label className="dialog-field">Radius [px]<input inputMode="numeric" value={radius} onChange={(event) => { setRadius(event.target.value); setError(""); }} /></label>
    </fieldset>
  </Dialog>;
}
