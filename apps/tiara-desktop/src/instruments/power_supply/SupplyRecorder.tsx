import { Rsx } from "../Rsx";
import { downloadCsv } from "../csv";
import type { Tick } from "../powerClock";
import type { PowerControl } from "../powerTypes";
import "./supply-recorder.css";

type Quantity = "voltage" | "current" | "power";
type Sample = { seconds: number; atPs?: Tick; channels: { volts: number; amperes: number; watts: number }[] };
type Window = { channel: number; quantity: Quantity; startSeconds: number; endSeconds: number };
type Analysis = Window & { count: number; mean: number; variance: number; minimum: number; maximum: number; range: number };
export type RecorderControl = { start: number } | "stop" | "clear" | { analyze: Window };
export interface RecorderReport
{
  running: boolean;
  periodSeconds: number;
  stop: "manual" | "full" | "clockLimit" | null;
  samples: Sample[];
  analysis: Analysis | null;
}
type Props = { recorder?: RecorderReport; send: (action: PowerControl) => Promise<void> };

const idle: RecorderReport = { running: false, periodSeconds: 1, stop: null, samples: [], analysis: null };

type RecorderCommand = { type: "StartCommand"; period: number }
  | { type: "StopCommand" | "ClearRecordCommand" }
  | { type: "AnalyzeCommand"; analyze: Window }
  | { type: "ExportRecordCommand"; header: string; rows: string[][] };

export function SupplyRecorder({ recorder = idle, send }: Props)
{
  function dispatch(command: RecorderCommand) {
    switch (command.type) {
      case "StartCommand": return send({ recorder: { start: command.period } });
      case "StopCommand": return send({ recorder: "stop" });
      case "AnalyzeCommand": return send({ recorder: { analyze: command.analyze } });
      case "ExportRecordCommand": return downloadCsv("supply-record.csv", command.header, command.rows);
      case "ClearRecordCommand": return send({ recorder: "clear" });
    }
  }
  return <Rsx view="SupplyRecorder" send={dispatch} snapshot={recorder} />;
}
