import { ResultDialog } from "./AcTransferResults";

type Edge = { atPs: number; level: "low" | "high" | "dontCare" | "highImpedance" };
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
  return <ResultDialog view="DigitalAnalysis" data={{ ...data, busy }} close={close}
    digital={(end, ideal) => { if (!busy) void run({ kind: data.kind, end: end ?? undefined, ideal }); }} />;
}
