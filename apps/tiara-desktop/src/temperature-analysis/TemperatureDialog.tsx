import { useState } from "react";
import type { TemperatureSettings } from "../analysis";
import { Dialog } from "../shared/Dialog";

interface Props
{
  settings: TemperatureSettings;
  busy: boolean;
  helpAvailable: boolean;
  onSubmit: (settings: TemperatureSettings) => Promise<string | null>;
  onCancel: () => void;
  onHelp: () => void;
}

export function TemperatureDialog({ settings, busy, helpAvailable, onSubmit, onCancel, onHelp }: Props)
{
  const [draft, setDraft] = useState(() => structuredClone(settings));
  const [error, setError] = useState("");
  return <Dialog title="Temperature Analysis" busy={busy} error={error} onCancel={onCancel}
    onHelp={onHelp} helpAvailable={helpAvailable}
    onSubmit={() => { void onSubmit(draft).then((why) => { if (why) { setError(why); } }); }}>
    {([["Start temperature [C]", "start"], ["End temperature [C]", "end"], ["Number of points", "points"]] as const).map(([label, key]) =>
      <label className="dialog-field" key={key}>{label}<input value={draft[key]} maxLength={256}
        onChange={(event) => { setError(""); setDraft({ ...draft, [key]: event.target.value }); }} /></label>)}
  </Dialog>;
}
