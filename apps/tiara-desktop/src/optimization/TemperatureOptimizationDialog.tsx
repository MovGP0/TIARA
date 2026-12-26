import { useRef, useState } from "react";
import * as bridge from "../bridge";
import { Dialog } from "../shared/Dialog";
import type { TemperatureOptimizationInfo } from "./types";

interface Props
{
  initial: TemperatureOptimizationInfo;
  onClose: (report?: string) => void;
}

export function TemperatureOptimizationDialog({ initial, onClose }: Props)
{
  const [draft, setDraft] = useState(() => structuredClone(initial.draft));
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const stopping = useRef(false);
  async function submit()
  {
    setBusy(true); setError("");
    try
    {
      const result = await bridge.temperatureOptimization(initial.session, draft);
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
    <p>Find a nominal resistance for <strong>{initial.control}</strong> that brings V({initial.node}) at {initial.target} to the voltage goal.</p>
    {([
      ["celsius", "Resistor temperature [°C]"], ["ppm", "Temperature coefficient TC1 [ppm/K]"],
      ["volts", "Voltage goal [V]"], ["from", "Lower resistance [Ω]"], ["to", "Upper resistance [Ω]"],
    ] as const).map(([field, label]) => <label key={field} className="dialog-field">{label}
      <input value={draft[field]} required maxLength={128} onChange={(event) =>
      {
        setError(""); setDraft({ ...draft, [field]: event.target.value });
      }} />
    </label>)}
    <p>The bounds refer to 27 °C. Only {initial.control} changes temperature. The result is a suggestion and leaves the schematic unchanged.</p>
  </Dialog>;
}
