import { useId, useMemo, useState } from "react";
import type { AnalysisRun } from "../analysis";
import { engineeringReading } from "../analysis-results/axes";
import { RunResults } from "../analysis-results/RunResults";
import { trapFocus, useModal } from "../shared/modal";

const levels = { low: "0", high: "1", dontCare: "X", highImpedance: "Z" };
type Edge = { atPs: number; level: keyof typeof levels };
export interface DigitalSettings { kind: "digitalTransient"; end?: string; ideal?: boolean }
export interface DigitalReport {
  kind: "digitalTransient"; startPs: number; endPs: number; ideal: boolean;
  lanes: [string, Edge[]][];
}

interface Props {
  data: DigitalReport;
  busy: boolean;
  run: (settings: DigitalSettings) => Promise<string>;
  close: () => void;
}

export function DigitalAnalysis({ data, busy, run, close }: Props)
{
  const ref = useModal();
  const id = useId();
  const [mode, setMode] = useState<"Curves" | "Table">("Curves");
  const [end, setEnd] = useState("");
  const [ideal, setIdeal] = useState(data.ideal);
  const output = useMemo<AnalysisRun>(() =>
  {
    const digital = data.lanes.map(([name, edges]) => ({
      name, members: [], events: edges.map(edge => ({ time: edge.atPs / 1e12, value: levels[edge.level] })),
    }));
    return {
      title: "Digital Transient", summary: data.ideal ? "Ideal gates" : "Typical propagation delays",
      engine: "TIARA", domain: "time", table: { columns: [], rows: [] },
      archive: { plots: [{ title: "Digital timing", xLabel: "Time [s]", yLabel: "Logic", logarithmic: false,
        xRange: [data.startPs / 1e12, data.endPs / 1e12], curves: [], digital }] },
    };
  }, [data]);
  return <dialog ref={ref} className="workbench-dialog netlist-transfer" aria-labelledby={id}
    onCancel={event => { event.preventDefault(); close(); }}
    onKeyDown={event => { event.stopPropagation(); trapFocus(event, ref.current!); }}>
    <header>
      <h2 id={id}>{output.title}</h2>
      <button type="button" disabled={busy} aria-label="Close digital results" onClick={close}>×</button>
    </header>
    <form className="transfer-controls" onSubmit={event =>
    {
      event.preventDefault();
      if (!busy) { void run({ kind: data.kind, end: end.trim() || undefined, ideal }); }
    }}>
      <label>Stop time <input value={end} placeholder=".TRAN or 1u" size={11} disabled={busy}
        onChange={event => setEnd(event.target.value)} /></label>
      <label><input type="checkbox" checked={ideal} disabled={busy}
        onChange={event => setIdeal(event.target.checked)} /> Ideal gates</label>
      <button className="primary" type="submit" disabled={busy}>Run</button>
      <span className="toolbar-spacer" />
      {(["Curves", "Table"] as const).map(item => <button key={item} type="button"
        aria-pressed={mode === item} onClick={() => setMode(item)}>{item}</button>)}
    </form>
    <RunResults run={output} mode={mode} />
    <footer>
      <span>{output.summary} · {data.lanes.length} signals · {engineeringReading(data.startPs / 1e12, "s")} – {engineeringReading(data.endPs / 1e12, "s")}</span>
      <span className="toolbar-spacer" />
      <button type="button" disabled={busy} onClick={close}>Close</button>
    </footer>
  </dialog>;
}
