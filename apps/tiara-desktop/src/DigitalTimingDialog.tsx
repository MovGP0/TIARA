import { useState } from "react";
import type { AnalysisStatus } from "./analysis";
import * as bridge from "./bridge";
import { Dialog } from "./shared/Dialog";
import { HdlDebugger } from "./hdl-debugger/HdlDebugger";

interface Props
{
  initialEnd: string;
  owner: string;
  debugOwner?: string;
  helpAvailable: boolean;
  onClose: () => void;
  onResult: (status: AnalysisStatus) => void;
}

export function DigitalTimingDialog({ initialEnd, owner, debugOwner, helpAvailable, onClose, onResult }: Props)
{
  const [end, setEnd] = useState(initialEnd);
  const [ideal, setIdeal] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [recording, setRecording] = useState<bridge.HdlDebug>();

  async function submit()
  {
    setBusy(true);
    setError("");
    try {
      if (debugOwner) {
        const run = await bridge.debugHdl(debugOwner, end.trim(), ideal);
        if (run.trace) setRecording(run);
        else onResult(run.analysis);
      } else onResult(await bridge.runDigitalTiming(end.trim(), ideal, owner));
    }
    catch (reason) { setError(String(reason)); setBusy(false); }
  }

  if (recording?.trace) {
    return <HdlDebugger trace={recording.trace} onClose={() => onResult(recording.analysis)} />;
  }
  return <Dialog title="Digital Timing Analysis" busy={busy} error={error}
    onSubmit={() => void submit()} onCancel={onClose} helpAvailable={helpAvailable}
    onHelp={() => void bridge.helpDigitalTiming().catch((reason) => setError(String(reason)))}>
    <label className="dialog-field">End time [s]
      <input value={end} maxLength={256} onChange={(event) => { setEnd(event.target.value); setError(""); }} />
    </label>
    <label><input type="checkbox" checked={ideal} onChange={(event) => setIdeal(event.target.checked)} />Ideal components</label>
    {debugOwner && <p>HDL debugger enabled. Step through recorded assignments before viewing the timing diagram.</p>}
  </Dialog>;
}
