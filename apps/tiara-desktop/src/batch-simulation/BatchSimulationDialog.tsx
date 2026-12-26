import { useState } from "react";
import { AcTransferFields } from "../ac-transfer-analysis/AcTransferDialog";
import { DcSweepFields } from "../dc-transfer-analysis/DcTransferDialog";
import { restoreDcInputs } from "../dc-transfer-analysis/sweepInputs";
import { NoiseFields } from "../noise-analysis/NoiseAnalysisDialog";
import { Dialog } from "../shared/Dialog";
import { TransientFields } from "../transient-analysis/TransientDialog";
import { batchAnalyses } from "./types";
import type { BatchAnalysis, BatchDialogInfo, BatchIssue, BatchSettings } from "./types";

interface Props
{
  info: BatchDialogInfo;
  busy: boolean;
  onSubmit: (draft: BatchSettings) => Promise<BatchIssue[]>;
  onCancel: () => void;
  onHelp: () => void;
}

const pages = Object.keys(batchAnalyses) as BatchAnalysis[];

export function BatchSimulationDialog({ info, busy, onSubmit, onCancel, onHelp }: Props)
{
  const [draft, setDraft] = useState(() => ({
    ...structuredClone(info.settings),
    dcTransfer: restoreDcInputs(info.settings.dcTransfer, info.sources, true),
  }));
  const [page, setPage] = useState<BatchAnalysis>("transient");
  const [nested, setNested] = useState(false);
  const [issues, setIssues] = useState<BatchIssue[]>([]);
  const [error, setError] = useState("");
  function change(update: Partial<BatchSettings>)
  {
    setIssues([]); setError(""); setDraft((current) => ({ ...current, ...update }));
  }
  async function submit()
  {
    setError("");
    try
    {
      const failures = await onSubmit(draft);
      setIssues(failures);
      if (failures.length) { setPage(failures[0].analysis); }
    }
    catch (reason) { setError(String(reason)); }
  }
  return <Dialog title="Batch Simulation" busy={busy} error={error} onCancel={onCancel} onHelp={onHelp}
    helpAvailable={info.helpAvailable} onSubmit={() => { void submit(); }}>
    <div role="tablist" className="dialog-tabs" aria-label="Batch analyses">
      {pages.map((kind) => <button key={kind} type="button" role="tab" aria-selected={page === kind}
        onClick={() => setPage(kind)}>{batchAnalyses[kind]}</button>)}
    </div>
    <section role="tabpanel" aria-label={batchAnalyses[page]}>
      <label className="dialog-check"><input type="checkbox" checked={draft.included[page]}
        onChange={(event) => change({ included: { ...draft.included, [page]: event.target.checked } })} />
        Add {batchAnalyses[page]} to batch</label>
      {page === "transient" && <TransientFields draft={draft.transient} change={(update) => change({ transient: { ...draft.transient, ...update } })} />}
      {/* FUN_01c49730 hides the shared preference in the batch frame. */}
      {page === "acTransfer" && <AcTransferFields loopGainAvailable={false} draft={draft.acTransfer} change={(update) => change({ acTransfer: { ...draft.acTransfer, ...update } })} />}
      {page === "dcTransfer" && <>
        <div className="dialog-tabs" role="tablist" aria-label="DC sweep settings">
          {[false, true].map((isNested) => <button key={String(isNested)} type="button" role="tab" aria-selected={nested === isNested}
            onClick={() => setNested(isNested)}>{isNested ? "Nested sweep" : "Main sweep"}</button>)}
        </div>
        <DcSweepFields sweep={nested ? draft.dcTransfer.nested : draft.dcTransfer.main} nested={nested} sources={info.sources} batch
          change={(update) =>
          {
            const key = nested ? "nested" : "main";
            change({ dcTransfer: { ...draft.dcTransfer, [key]: { ...draft.dcTransfer[key], ...update } } });
          }} />
        <label className="dialog-check"><input type="checkbox" checked={draft.nestedEnabled}
          onChange={(event) => change({ nestedEnabled: event.target.checked })} />Enable nested sweep</label>
        <label className="dialog-check"><input type="checkbox" checked={draft.dcTransfer.hysteresis}
          onChange={(event) => change({ dcTransfer: { ...draft.dcTransfer, hysteresis: event.target.checked } })} />Enable hysteresis run</label>
      </>}
      {page === "noise" && <NoiseFields settings={draft.noise} change={(update) => change({ noise: { ...draft.noise, ...update } })} />}
    </section>
    {issues.length > 0 && <ul className="dialog-error" role="alert">
      {issues.map(({ analysis, message }) => <li key={analysis}>{batchAnalyses[analysis]} — {message}</li>)}
    </ul>}
  </Dialog>;
}
