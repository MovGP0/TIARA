import { useState } from "react";
import { Dialog } from "../shared/Dialog";

export function AcTimeDialog({ busy, onCancel, onSubmit }: {
  busy: boolean; onCancel: () => void; onSubmit: (cycles: number) => Promise<string | null>;
})
{
  const [cycles, setCycles] = useState("2");
  const [error, setError] = useState("");
  function accept()
  {
    const count = Number(cycles);
    if (!Number.isInteger(count) || count < 1 || count > 100)
    {
      setError("Choose 1 to 100 complete cycles.");
      return;
    }
    void onSubmit(count).then(why => setError(why ?? ""));
  }
  return <Dialog helpAvailable={false} showHelp={false} title="AC Time Function" busy={busy} initialFocus="input" error={error}
    onSubmit={accept} onCancel={onCancel}>
    <p>Plot steady-state voltages and currents at the generator frequency. Startup transients are excluded.</p>
    <label className="dialog-field">Cycles<input inputMode="numeric" value={cycles}
      onChange={event => { setCycles(event.target.value); setError(""); }} /></label>
  </Dialog>;
}
