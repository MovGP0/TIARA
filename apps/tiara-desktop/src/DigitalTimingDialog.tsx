import { useState } from "react";
import type { AnalysisStatus } from "./analysis";
import * as bridge from "./bridge";
import { Dialog } from "./shared/Dialog";

interface Props
{
  initialEnd: string;
  helpAvailable: boolean;
  onClose: () => void;
  onResult: (status: AnalysisStatus) => void;
}

export function DigitalTimingDialog({ initialEnd, helpAvailable, onClose, onResult }: Props)
{
  const [end, setEnd] = useState(initialEnd);
  const [ideal, setIdeal] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  async function submit()
  {
    setBusy(true);
    setError("");
    try { onResult(await bridge.runDigitalTiming(end.trim(), ideal)); }
    catch (reason) { setError(String(reason)); setBusy(false); }
  }

  return <Dialog title="Digital Timing Analysis" busy={busy} error={error}
    onSubmit={() => void submit()} onCancel={onClose} helpAvailable={helpAvailable}
    onHelp={() => void bridge.helpDigitalTiming().catch((reason) => setError(String(reason)))}>
    <label className="dialog-field">End time [s]
      <input value={end} maxLength={256} onChange={(event) => { setEnd(event.target.value); setError(""); }} />
    </label>
    <label><input type="checkbox" checked={ideal} onChange={(event) => setIdeal(event.target.checked)} />Ideal components</label>
  </Dialog>;
}
