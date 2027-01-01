import { useId, useLayoutEffect, useState } from "react";
import type { AnalysisRun, PhasorVector, TransientSettings } from "../analysis";
import { engineeringReading } from "../analysis-results/axes";
import { RunResults } from "../analysis-results/RunResults";
import { trapFocus, useModal } from "../shared/modal";
import { Rsx } from "../instruments/Rsx";
import "./harmonic-analysis.css";

type Tones = {
  kind: "acMultisine"; source?: string | null; output?: string | null; startFrequency?: string; endFrequency?: string;
  points?: string; sweepType?: "linear" | "logarithmic"; amplitude?: string; cycles?: number; settling?: string;
  startingPoint?: TransientSettings["startingPoint"]; impulseWidth?: string | null;
};
export type HarmonicSettings = Tones | { kind: "acVectorDiagram"; frequency?: string | null }
  | { kind: "acTimeFunction"; frequency?: string | null; cycles?: number | null };
type Result = { type: "phasors"; frequency: number; vectors: PhasorVector[] }
  | { type: "waveforms"; frequency: number; columns: string[]; rows: number[][] }
  | { type: "response"; rows: number[][] };
export type HarmonicReport = HarmonicSettings & { sources: string[]; nodes: string[]; result: Result | null };
type Props = {
  data: HarmonicReport;
  busy: boolean;
  run: (settings: HarmonicSettings) => Promise<string>;
  close: () => void;
};

type Command =
  | { type: "RunCommand"; settings: HarmonicSettings }
  | { type: "ResultsCommand"; run: AnalysisRun }
  | { type: "ModeCommand"; mode: "Curves" | "Table" }
  | { type: "SettingsCommand" | "CloseCommand" };

function HarmonicDialog({ data, busy, run, close }: Props)
{
  const ref = useModal();
  const id = useId();
  const [error, setError] = useState("");
  const [viewer, setViewer] = useState<AnalysisRun | null>();
  const [mode, setMode] = useState<"Curves" | "Table">("Curves");

  useLayoutEffect(() => {
    if (viewer === undefined) return;
    ref.current?.querySelector<HTMLElement>(viewer ? "button" : "input, select")?.focus();
  }, [ref, viewer]);

  function send(command: Command) {
    switch (command.type) {
      case "RunCommand": if (!busy) void run(command.settings).then(setError); return;
      case "CloseCommand": return close();
      case "SettingsCommand": return setViewer(null);
      case "ResultsCommand": return setViewer(command.run);
      case "ModeCommand": return setMode(command.mode);
    }
  }

  const reading = data.result && "frequency" in data.result
    ? engineeringReading(data.result.frequency, "Hz") : undefined;
  return <dialog ref={ref} className={viewer ? "workbench-dialog netlist-transfer" : "workbench-dialog"}
    aria-labelledby={id}
    onCancel={event => { event.preventDefault(); close(); }}
    onKeyDown={event => { event.stopPropagation(); trapFocus(event, ref.current!); }}>
    <Rsx view="HarmonicAnalysis"
      snapshot={{ data, id, busy, error, reading }}
      send={send}
      slots={{
        results: viewer && <RunResults run={viewer} mode={mode}
          axisLabels={viewer.domain === "time" ? { xLabel: "Time [s]", yLabel: "Voltage [V]" } : undefined} />,
      }}
    />
  </dialog>;
}

export function HarmonicAnalysis(props: Props)
{
  // A new native report replaces the draft even when two runs have identical values.
  const [owner, setOwner] = useState({ report: props.data, generation: 0 });
  if (owner.report !== props.data) {
    setOwner({ report: props.data, generation: owner.generation + 1 });
  }
  return <HarmonicDialog key={owner.generation} {...props} />;
}
