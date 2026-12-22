import { useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { NoiseDiagram, NoiseDialogInfo, NoiseSettings } from "./types";

const diagrams: [NoiseDiagram, string][] = [
  ["output", "Output Noise"], ["input", "Input Noise"],
  ["total", "Total Noise"], ["signalToNoise", "Signal to Noise"],
];

export function NoiseFields({ settings, change }: { settings: NoiseSettings; change: (update: Partial<NoiseSettings>) => void })
{
  return <>
    {([["Start frequency [Hz]", "startFrequency"], ["End frequency [Hz]", "endFrequency"],
      ["Number of points", "points"], ["S/N signal amplitude", "signalAmplitude"]] as const).map(([label, key]) =>
      <label key={key} className="dialog-field">{label}<input maxLength={256} value={settings[key]}
        onChange={(event) => change({ [key]: event.target.value })} /></label>)}
    <fieldset className="dialog-options"><legend>Diagram</legend>
      {diagrams.map(([kind, label]) => <label key={kind}><input type="checkbox" checked={settings.diagrams.includes(kind)}
        onChange={(event) => change({ diagrams: event.target.checked
          ? [...settings.diagrams, kind] : settings.diagrams.filter((item) => item !== kind) })} />{label}</label>)}
    </fieldset>
  </>;
}

interface Props
{
  info: NoiseDialogInfo;
  busy: boolean;
  onSubmit: (draft: NoiseSettings) => Promise<void>;
  onCancel: () => void;
  onHelp: () => void;
}

export function NoiseAnalysisDialog({ info, busy, onSubmit, onCancel, onHelp }: Props)
{
  const [draft, setDraft] = useState(() => structuredClone(info.settings));
  const [error, setError] = useState("");
  function change(update: Partial<NoiseSettings>)
  {
    setError(""); setDraft((current) => ({ ...current, ...update }));
  }
  return <Dialog title="Noise Analysis" busy={busy} error={error} onCancel={onCancel} onHelp={onHelp}
    helpAvailable={info.helpAvailable} onSubmit={() =>
    {
      setError("");
      void onSubmit(draft).catch((reason) => setError(String(reason)));
    }}>
    <NoiseFields settings={draft} change={change} />
  </Dialog>;
}
