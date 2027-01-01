import { Rsx } from "../instruments/Rsx";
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

  return <Rsx<"choose" | "confirm" | "discard" | "remove"> view="ProteusModelPicker"
    snapshot={{ selected, pending, busy, error, library: group.source === "spice" ? group.library : null }}
    send={action => void act(action)} />;
}
