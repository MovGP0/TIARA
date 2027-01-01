import { useRef, useState } from "react";
import type { TemperatureSettings } from "../analysis";
import { Rsx } from "../instruments/Rsx";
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
  const draft = useRef(settings);
  const [error, setError] = useState("");
  return <Dialog title="Temperature Analysis" busy={busy} error={error} onCancel={onCancel}
    onHelp={onHelp} helpAvailable={helpAvailable}
    onSubmit={() => { void onSubmit(draft.current).then((why) => { if (why) { setError(why); } }); }}>
    <Rsx view="TemperatureDialog" snapshot={settings}
      send={(next: TemperatureSettings) => { draft.current = next; setError(""); }} />
  </Dialog>;
}
