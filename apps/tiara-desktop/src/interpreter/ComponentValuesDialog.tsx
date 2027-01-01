import { Rsx } from "../instruments/Rsx";
import { useRef, useState } from "react";
import { applyInterpreterValues, discardInterpreterValues, type InterpreterProposal } from "../bridge";
import { ComponentChanges } from "../design-tool/ComponentChanges";
import { Dialog } from "../shared/Dialog";
import type { Snapshot } from "../types";

interface Props
{
  proposal: InterpreterProposal;
  onApply: (snapshot: Snapshot) => void;
  onCancel: () => void;
}

export function ComponentValuesDialog({ proposal, onApply, onCancel }: Props)
{
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const running = useRef(false);

  async function finish(accept: boolean)
  {
    if (running.current) { return; }
    running.current = true;
    setBusy(true);
    setError("");
    try
    {
      if (accept) { onApply(await applyInterpreterValues(proposal.id)); }
      else { await discardInterpreterValues(proposal.id); onCancel(); }
    }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }

  return <Dialog title="Apply component values?" busy={busy} error={error} showHelp={false}
    helpAvailable={false} initialFocus="footer button[type=button]" onCancel={() => void finish(false)}
    onSubmit={() => void finish(true)} submitLabel="Apply">
    <Rsx view="ComponentValuesDialog" snapshot={null} slots={{
      changes: <ComponentChanges changes={proposal.changes} />,
    }} />
  </Dialog>;
}
