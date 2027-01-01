import { useRef, useState } from "react";
import * as bridge from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import type { TemperatureOptimizationDraft, TemperatureOptimizationInfo } from "./types";

interface Props
{
  initial: TemperatureOptimizationInfo;
  onClose: (report?: string) => void;
}

export function TemperatureOptimizationDialog({ initial, onClose }: Props)
{
  const draft = useRef(initial.draft);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const stopping = useRef(false);
  async function submit()
  {
    setBusy(true); setError("");
    try
    {
      const result = await bridge.temperatureOptimization(initial.session, draft.current);
      if (!stopping.current) { onClose(result.text); }
    }
    catch (why) { if (!stopping.current) { setError(String(why)); setBusy(false); } }
  }
  async function cancel()
  {
    if (stopping.current) { return; }
    stopping.current = true;
    try { await bridge.cancelTemperatureOptimization(initial.session); onClose(); }
    catch (why) { setError(String(why)); stopping.current = false; setBusy(false); }
  }
  return <Dialog title="Temperature Optimization" busy={busy} error={error} onCancel={() => { void cancel(); }}
    onSubmit={() => { void submit(); }} helpAvailable={false} showHelp={false} initialFocus="input" submitLabel="Calculate"
    actions={busy ? <button type="button" onClick={() => { void cancel(); }}>Stop search</button> : undefined}>
    <Rsx view="TemperatureOptimizationDialog" key={initial.session} snapshot={initial}
      send={(next: TemperatureOptimizationDraft) => { draft.current = next; setError(""); }} />
  </Dialog>;
}
