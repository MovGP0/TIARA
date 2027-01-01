import { Rsx } from "../Rsx";
import type { RFScanEvent, RFScanSettings, RFScanStatus } from "../rfTypes";

const initial: RFScanSettings = { mode: "once", sweep: "auto", point: "auto", falling: false };
type ScanCommand = { type: "mode"; value: RFScanSettings["mode"] }
  | { type: "sweep" | "point"; value: RFScanSettings["point"] }
  | { type: "edge"; value: "rising" | "falling" } | { type: RFScanEvent };

export function RFScan({ settings = initial, status, discrete, disabled, change, event }: {
  settings?: RFScanSettings; status?: RFScanStatus | null; discrete: boolean; disabled: boolean;
  change: (next: RFScanSettings) => void; event: (event: RFScanEvent) => void;
})
{
  function dispatch(command: ScanCommand) {
    switch (command.type) {
      case "mode": return change({ ...settings, mode: command.value });
      case "sweep": case "point": return change({ ...settings, [command.type]: command.value });
      case "edge": return change({ ...settings, falling: command.value === "falling" });
      default: return event(command.type);
    }
  }
  return <Rsx view="RfScan" send={dispatch} snapshot={{
    ...settings, disabled, discrete, phase: status?.phase ?? "idle", cycle: status?.cycle ?? 0,
  }} />;
}
