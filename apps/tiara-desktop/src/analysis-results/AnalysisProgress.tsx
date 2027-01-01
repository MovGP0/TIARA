import { Rsx } from "../instruments/Rsx";
import { useState } from "react";
import { cancelAnalysisRun } from "../bridge";
import { trapFocus, useModal } from "../shared/modal";

export function AnalysisProgress({ runId }: { runId: string })
{
  const ref = useModal("button");
  const [status, setStatus] = useState<"running" | "cancelling" | "finishing">("running");
  const [error, setError] = useState("");

  async function cancel()
  {
    if (status !== "running") { return; }
    setError("");
    setStatus("cancelling");
    try
    {
      // Only analysis_run decides the outcome, even if it finishes during cancellation.
      if (!await cancelAnalysisRun(runId)) { setStatus("finishing"); }
    }
    catch (reason)
    {
      setError(String(reason));
      setStatus("running");
    }
  }

  return <dialog ref={ref} className="workbench-dialog" aria-label="Analysis in progress" aria-modal="true" tabIndex={-1}
    onCancel={(event) => { event.preventDefault(); void cancel(); }}
    onKeyDown={(event) =>
    {
      if (event.repeat && event.key === "Enter") { event.preventDefault(); }
      trapFocus(event, ref.current!);
    }}>
    <Rsx view="AnalysisProgress" snapshot={{ status, error }} send={() => void cancel()} />
  </dialog>;
}
