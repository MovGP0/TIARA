import { useState } from "react";
import { ResultDialog } from "./AcTransferResults";
import { Controls, initial, titles, type Draft, type PeriodicSettings, type PeriodicReport } from "./periodic/Controls";
import "./periodic/view.css";

export type { PeriodicSettings, PeriodicReport } from "./periodic/Controls";

export function PeriodicAnalysis({ data, busy, run, close }: {
  data: PeriodicReport; busy: boolean; run: (settings: PeriodicSettings) => Promise<string>; close: () => void;
})
{
  const [edit, setEdit] = useState<{ owner: PeriodicReport; draft: Draft }>();
  const [error, setError] = useState("");
  const changed = edit?.owner === data;
  const draft = changed ? edit.draft : initial(data);
  return <ResultDialog view="PeriodicAnalysis"
    data={{ kind: data.kind, title: titles[data.kind], result: changed ? null : data.result, changed, busy, error }}
    close={() => { if (!busy) close(); }}
    periodic={() => {
      if (busy) return;
      setError("");
      void run(draft).then(setError);
    }}
    controls={<Controls draft={draft} outputs={data.outputs} change={next => {
      setError("");
      setEdit({ owner: data, draft: next });
    }} />}
  />;
}
