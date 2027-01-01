import { Rsx } from "./instruments/Rsx";
import { useRef, useState } from "react";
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

type TimingCommand = { end: string; ideal: boolean; edited: boolean };

export function DigitalTimingDialog({ initialEnd, owner, debugOwner, helpAvailable, onClose, onResult }: Props)
{
  const draft = useRef({ end: initialEnd.trim(), ideal: false });
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [recording, setRecording] = useState<bridge.HdlDebug>();

  async function submit()
  {
    const { end, ideal } = draft.current;
    setBusy(true);
    setError("");
    try {
      if (debugOwner) {
        const run = await bridge.debugHdl(debugOwner, end, ideal);
        if (run.trace) setRecording(run);
        else onResult(run.analysis);
      } else onResult(await bridge.runDigitalTiming(end, ideal, owner));
    }
    catch (reason) { setError(String(reason)); setBusy(false); }
  }

  if (recording?.trace) {
    return <HdlDebugger trace={recording.trace} onClose={() => onResult(recording.analysis)} />;
  }
  return <Dialog title="Digital Timing Analysis" busy={busy} error={error}
    onSubmit={() => void submit()} onCancel={onClose} helpAvailable={helpAvailable}
    onHelp={() => void bridge.helpDigitalTiming().catch((reason) => setError(String(reason)))}>
    <Rsx view="DigitalTimingDialog" snapshot={{ end: initialEnd, debug: !!debugOwner }}
      send={(command: TimingCommand) => {
        draft.current = command;
        if (command.edited) { setError(""); }
      }} />
  </Dialog>;
}
