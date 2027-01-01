import { useRef, useState } from "react";
import { restoreDcInputs } from "../dc-transfer-analysis/sweepInputs";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import type { BatchAnalysis, BatchDialogInfo, BatchIssue, BatchSettings } from "./types";

interface Props
{
  info: BatchDialogInfo;
  busy: boolean;
  onSubmit: (draft: BatchSettings) => Promise<BatchIssue[]>;
  onCancel: () => void;
  onHelp: () => void;
}

export function BatchSimulationDialog({ info, busy, onSubmit, onCancel, onHelp }: Props)
{
  const [settings] = useState(() => ({
    ...info.settings,
    dcTransfer: restoreDcInputs(info.settings.dcTransfer, info.sources, true),
  }));
  const draft = useRef(settings);
  const [issues, setIssues] = useState<BatchIssue[]>([]);
  const [failure, setFailure] = useState<{ revision: number; failure?: BatchAnalysis }>({ revision: 0 });
  const [error, setError] = useState("");
  async function submit()
  {
    setError("");
    try
    {
      const failures = await onSubmit(draft.current);
      setIssues(failures);
      if (failures.length) { setFailure(last => ({ revision: last.revision + 1, failure: failures[0].analysis })); }
    }
    catch (reason) { setError(String(reason)); }
  }
  return <Dialog title="Batch Simulation" busy={busy} error={error} onCancel={onCancel} onHelp={onHelp}
    helpAvailable={info.helpAvailable} onSubmit={() => { void submit(); }}>
    <Rsx view="BatchSimulationDialog" key={info.session} snapshot={{ settings, sources: info.sources, issues, ...failure }}
      send={(next: BatchSettings) => {
        draft.current = next;
        setIssues([]);
        setError("");
      }} />
  </Dialog>;
}
