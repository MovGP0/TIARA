import { useId, useState, type ReactNode } from "react";
import type { AnalysisRun } from "../analysis";
import { RunResults } from "../analysis-results/RunResults";
import { Rsx } from "../instruments/Rsx";
import { trapFocus, useModal } from "../shared/modal";
import type { AcTransferReply } from "./types";

type Data = Extract<AcTransferReply, { type: "acResults" }>;
type PlotCommand = {
  type: "PlotCommand"; run: AnalysisRun; key: string;
  axes: { xLabel: string; yLabel: string } | null;
};
type ResultsCommand = PlotCommand
  | { type: "ModeCommand"; mode: "Curves" | "Table" }
  | { type: "CloseCommand" | "FocusCommand" | "PeriodicCommand" }
  | { type: "DigitalCommand"; end: string | null; ideal: boolean };

interface Props {
  view: "AcTransferResults" | "DigitalAnalysis" | "NoiseResults" | "PeriodicAnalysis" | "TransferResults" | "TransientResults";
  data: unknown;
  close: () => void;
  controls?: ReactNode;
  periodic?: () => void;
  digital?: (end: string | null, ideal: boolean) => void;
}

// Keep one native dialog and one plot viewer mounted as the RSX controls change.
export function ResultDialog({ view, data, close, controls, periodic, digital }: Props)
{
  const ref = useModal();
  const id = useId();
  const [plot, setPlot] = useState<PlotCommand>();
  const [mode, setMode] = useState<"Curves" | "Table">("Curves");
  function send(command: ResultsCommand) {
    switch (command.type) {
      case "FocusCommand": {
        const dialog = ref.current;
        (dialog?.querySelector<HTMLElement>("input, select") ?? dialog?.querySelector("button"))?.focus();
        return;
      }
      case "CloseCommand": return close();
      case "PlotCommand": return setPlot(command);
      case "ModeCommand": return setMode(command.mode);
      case "DigitalCommand": return digital?.(command.end, command.ideal);
      case "PeriodicCommand": return periodic?.();
    }
  }
  return <dialog ref={ref} className={"workbench-dialog netlist-transfer" + (periodic ? " netlist-periodic" : "")}
    aria-labelledby={id}
    onCancel={event => { event.preventDefault(); close(); }}
    onKeyDown={event => { event.stopPropagation(); trapFocus(event, ref.current!); }}>
    <Rsx view={view} snapshot={{ id, data }} send={send}
      slots={{
        controls,
        results: plot && <RunResults key={plot.key} run={plot.run} mode={mode} axisLabels={plot.axes ?? undefined} />,
      }} />
  </dialog>;
}

export function AcTransferResults({ data, close }: { data: Data; close: () => void })
{
  return <ResultDialog view="AcTransferResults" data={data} close={close} />;
}
