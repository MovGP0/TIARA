import { useRef, useState } from "react";
import { Rsx } from "../instruments/Rsx";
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
  const draft = useRef(initial.draft);
  const [error, setError] = useState("");
  return <Dialog title="AC Optimization" busy={busy} error={error} onCancel={onCancel}
    helpAvailable={false} showHelp={false} submitLabel="Calculate" initialFocus="input"
    onSubmit={() => { void onSubmit(draft.current).then((why) => { if (why) { setError(why); } }); }}>
    <Rsx view="AcOptimizationDialog" key={initial.session} snapshot={initial}
      send={(next: AcOptimizationDraft) => { draft.current = next; setError(""); }} />
  </Dialog>;
}
