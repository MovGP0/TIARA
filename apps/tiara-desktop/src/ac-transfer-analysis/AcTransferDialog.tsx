import { useState } from "react";
import type { AcDiagram, AcTransferSettings } from "../analysis";
import { Dialog } from "../shared/Dialog";

interface Props
{
  loopGainAvailable?: boolean; settings: AcTransferSettings; busy: boolean; helpAvailable: boolean;
  onSubmit: (settings: AcTransferSettings) => Promise<string | null>; onCancel: () => void; onHelp: () => void;
}
const diagrams: [AcDiagram, string][] = [["amplitude", "Amplitude"], ["phase", "Phase"], ["bode", "Ampl & Phase (Bode)"], ["nyquist", "Nyquist"], ["groupDelay", "Group Delay"]];

function integerText(value: string): string
{
  const text = value.trim();
  return /^\+?\d+$/.test(text) && Number(text) <= 4294967295 ? text : "100";
}

export function AcTransferDialog({ loopGainAvailable = true, settings, busy, helpAvailable, onSubmit, onCancel, onHelp }: Props)
{
  const [draft, setDraft] = useState(() => structuredClone(settings));
  const [error, setError] = useState("");
  function change(update: Partial<AcTransferSettings>) { setError(""); setDraft({ ...draft, ...update }); }
  return <Dialog title="AC Transfer Characteristic" busy={busy} error={error} onCancel={onCancel} onHelp={onHelp} helpAvailable={helpAvailable}
    onSubmit={() =>
    {
      const accepted = { ...draft, points: integerText(draft.points) };
      setDraft(accepted); void onSubmit(accepted).then((why) => { if (why) { setError(why); } });
    }}>
    <AcTransferFields draft={draft} change={change} loopGainAvailable={loopGainAvailable} normalizePoints />
  </Dialog>;
}

export function AcTransferFields({ draft, change, loopGainAvailable = false, normalizePoints = false }: { loopGainAvailable?: boolean; draft: AcTransferSettings; change: (update: Partial<AcTransferSettings>) => void; normalizePoints?: boolean })
{
  return <>
    <label className="dialog-field">Start frequency [Hz]<input value={draft.startFrequency} maxLength={256} onChange={(event) => change({ startFrequency: event.target.value })} /></label>
    <label className="dialog-field">End frequency [Hz]<input value={draft.endFrequency} maxLength={256} onChange={(event) => change({ endFrequency: event.target.value })} /></label>
    <label className="dialog-field">Number of points<input title="Total samples across the sweep. One point samples only the start frequency." value={draft.points} maxLength={256} onChange={(event) => change({ points: event.target.value })} onBlur={normalizePoints ? () => change({ points: integerText(draft.points) }) : undefined} /></label>
    <fieldset className="dialog-options"><legend>Sweep type</legend>
      {(["linear", "logarithmic"] as const).map((value) => <label key={value}><input type="radio" name="ac-sweep" checked={draft.sweepType === value} onChange={() => change({ sweepType: value })} />{value === "linear" ? "Linear" : "Logarithmic"}</label>)}
    </fieldset>
    <fieldset className="dialog-options"><legend>Diagram</legend>
      {diagrams.map(([value, label]) => <label key={value}><input type="checkbox" checked={draft.diagrams.includes(value)} onChange={(event) =>
      {
        const selected = new Set(draft.diagrams); if (event.target.checked) { selected.add(value); } else { selected.delete(value); }
        change({ diagrams: diagrams.map(([diagram]) => diagram).filter((diagram) => selected.has(diagram)) });
      }} />{label}</label>)}
    </fieldset>
    {loopGainAvailable && <label className="dialog-check"><input type="checkbox" checked={draft.loopGainOnly} onChange={(event) => change({ loopGainOnly: event.target.checked })} />Show Loop Gain output only</label>}
  </>;
}
