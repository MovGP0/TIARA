import { useState } from "react";
import { previewProteusModel, setProteusModel } from "../bridge";
import type { ModelGroup } from "./ModelRequirements";

export interface Preview
{
  token: string;
  file: string;
  name: string;
  family: string;
  line: number;
  positional: boolean;
  differentLibrary: boolean;
  terminals: [string, string][];
}

interface Props
{
  session: string;
  group: ModelGroup;
  index: number;
  selected?: Preview;
  onSelect: (candidate?: Preview) => void;
}

export function ModelPicker({ session, group, index, selected, onSelect }: Props)
{
  const [pending, setPending] = useState<Preview>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function act(action: "choose" | "confirm" | "discard" | "remove")
  {
    setError("");
    setBusy(true);
    try
    {
      if (action === "choose")
      {
        const candidate = await previewProteusModel(session, index);
        if (candidate) { setPending(candidate); }
        return;
      }
      const target = action === "remove" ? selected : pending;
      if (!target) { return; }
      await setProteusModel(session, index, target.token, action);
      if (action === "confirm") { onSelect(target); }
      if (action === "remove") { onSelect(); }
      else { setPending(undefined); }
    }
    catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }

  return <div className="proteus-picker" aria-busy={busy}>
    <div className="proteus-drive">
      <button type="button" disabled={busy} onClick={() => void act("choose")}>Choose SPICE library…</button>
      {selected && <>
        <strong>Selected · {selected.file} · line {selected.line} · {selected.name}</strong>
        <button type="button" disabled={busy} onClick={() => void act("remove")}>Remove selection</button>
      </>}
    </div>
    {error && <p className="proteus-gap" role="alert">{error}</p>}
    {pending && <div className="proteus-candidate">
      <strong>{pending.file} · line {pending.line} · {pending.family} · {pending.name}</strong>
      {pending.differentLibrary && group.source === "spice" &&
        <p className="proteus-gap">The project names {group.library}. Check that this file supplies the intended model.</p>}
      <p>{pending.positional ? "Numeric terminals give positions only. Verify each role against the library." :
        "Check the SPICE terminal order before confirming."}</p>
      <ol aria-label="Proposed SPICE terminal order">
        {pending.terminals.map(([role, terminal], i) => <li key={i}>{role === terminal ? role : role + " → " + terminal}</li>)}
      </ol>
      {pending.family === "NPN" && pending.terminals.length === 3 &&
        <p>This symbol has three pins. TIARA connects the transistor substrate to ground for simulation.</p>}
      <div className="proteus-drive">
        <button type="button" disabled={busy} onClick={() => void act("confirm")}>Confirm model and pin order</button>
        <button type="button" disabled={busy} onClick={() => void act("discard")}>Discard preview</button>
      </div>
    </div>}
  </div>;
}
