import { useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { AcOptimizationDraft, AcOptimizationInfo } from "./types";

interface Props
{
  initial: AcOptimizationInfo;
  busy: boolean;
  onSubmit: (draft: AcOptimizationDraft) => Promise<string | null>;
  onCancel: () => void;
}

export function AcOptimizationDialog({ initial, busy, onSubmit, onCancel }: Props)
{
  const [draft, setDraft] = useState(() => structuredClone(initial.draft));
  const [error, setError] = useState("");
  function change(update: Partial<AcOptimizationDraft>)
  {
    setError(""); setDraft((current) => ({ ...current, ...update }));
  }
  return <Dialog title="AC Optimization" busy={busy} error={error} onCancel={onCancel}
    helpAvailable={false} showHelp={false} submitLabel="Calculate" initialFocus="input"
    onSubmit={() => { void onSubmit(draft).then((why) => { if (why) { setError(why); } }); }}>
    <p>Control component: <strong>{initial.control}</strong> · Target component: {initial.target}</p>
    <label className="dialog-field">Output voltage magnitude
      <select value={draft.node} onChange={(event) => change({ node: event.target.value })}>
        {initial.nodes.map((node) => <option key={node} value={node}>|V({node})|</option>)}
      </select>
    </label>
    <label className="dialog-field">Frequency [Hz]
      <input value={draft.frequency} maxLength={256} required onChange={(event) => change({ frequency: event.target.value })} />
    </label>
    <label className="dialog-field">Voltage magnitude goal [V]
      <input value={draft.magnitude} maxLength={256} required onChange={(event) => change({ magnitude: event.target.value })} />
    </label>
    <label className="dialog-field">Lower control value [{initial.unit}]
      <input value={draft.from} maxLength={256} required onChange={(event) => change({ from: event.target.value })} />
    </label>
    <label className="dialog-field">Upper control value [{initial.unit}]
      <input value={draft.to} maxLength={256} required onChange={(event) => change({ to: event.target.value })} />
    </label>
    <p>The search returns a suggested R, L or C value within these limits. Enter the suggested value in Properties to use it.</p>
    <p>The endpoint responses must bracket the voltage goal.</p>
  </Dialog>;
}
