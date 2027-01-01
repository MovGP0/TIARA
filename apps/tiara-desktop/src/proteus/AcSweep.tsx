import { Rsx } from "../instruments/Rsx";
import { useRef, useState } from "react";
import { proteusAcSweep } from "../bridge";
import { analogSelection, type AnalysisProps } from "./OperatingPoint";
import { SweepPlot } from "./SweepPlot";

export interface Sweep
{
  source: number;
  output: number;
  start: number;
  stop: number;
  points: number;
  logarithmic: boolean;
}

type SweepCommand =
  | { type: "trace"; net: number }
  | { type: "run"; id: number; sweep: Sweep; current: boolean };

interface SweepResponse
{
  id: number;
  current: boolean;
  rows?: [number, number, number][];
  error?: string;
}

export function AcSweep(props: AnalysisProps)
{
  const { report, models, drives, wipers, net, trace, netName } = props;
  const [response, setResponse] = useState<SweepResponse>();
  const latest = useRef(0);
  const selection = analogSelection(props);
  if (!selection) { return null; }

  async function send(command: SweepCommand)
  {
    if (command.type === "trace") { trace(command.net); return; }
    const { id, sweep, current } = command;
    latest.current = id;
    setResponse(undefined);
    try
    {
      const rows = await proteusAcSweep(report.session, models, drives, wipers, sweep);
      if (latest.current === id) { setResponse({ id, current, rows }); }
    }
    catch (error)
    {
      if (latest.current === id) { setResponse({ id, current, error: String(error) }); }
    }
  }

  return <Rsx<SweepCommand> view="ProteusAcSweep" send={command => void send(command)}
    snapshot={{ sources: selection.sources, outputs: selection.outputs, reason: selection.reason, net,
      names: report.nets.map((_, i) => netName(i)), bindings: JSON.stringify([models, drives, wipers]), response }}
    slots={{ plot: response?.rows && <SweepPlot key={response.id} rows={response.rows} current={response.current} /> }} />;
}
