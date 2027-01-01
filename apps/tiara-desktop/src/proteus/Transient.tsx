import { useRef, useState } from "react";
import { proteusTransient } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { analogSelection, type AnalysisProps } from "./OperatingPoint";
import { TimePlot } from "./TimePlot";

type Waveform =
  | { kind: "constant"; value: number }
  | { kind: "sine"; offset: number; peak: number; frequency: number }
  | { kind: "pulse"; low: number; high: number; delay: number; rise: number; width: number; fall: number; period: number };

export interface Timing
{
  source: number;
  output: number;
  waveform: Waveform;
  stop: number;
  intervals: number;
  method: "trapezoidal" | "backwardEuler";
  zeroStorage: boolean;
}

type TransientCommand =
  | { type: "trace"; net: number }
  | { type: "run"; id: number; timing: Timing; unit: string };

interface TransientResponse
{
  id: number;
  unit: string;
  rows?: [number, number, number][];
  error?: string;
}

export function Transient(props: AnalysisProps)
{
  return <TransientSession key={props.report.session} {...props} />;
}

function TransientSession(props: AnalysisProps)
{
  const { report, models, drives, wipers, net, netName, trace } = props;
  const [response, setResponse] = useState<TransientResponse>();
  const latest = useRef(0);
  const selection = analogSelection(props);
  if (!selection) { return null; }

  async function send(command: TransientCommand)
  {
    if (command.type === "trace") { trace(command.net); return; }
    const { id, timing, unit } = command;
    latest.current = id;
    setResponse(undefined);
    try
    {
      const rows = await proteusTransient(report.session, models, drives, wipers, timing);
      if (latest.current === id) { setResponse({ id, unit, rows }); }
    }
    catch (error)
    {
      if (latest.current === id) { setResponse({ id, unit, error: String(error) }); }
    }
  }

  return <Rsx<TransientCommand> view="ProteusTransient" send={command => void send(command)}
    snapshot={{ sources: selection.sources, outputs: selection.outputs, reason: selection.reason, net,
      names: report.nets.map((_, index) => netName(index)), bindings: JSON.stringify([models, drives, wipers]), response }}
    slots={{ plot: response?.rows && <TimePlot key={response.id} rows={response.rows} unit={response.unit} /> }} />;
}
