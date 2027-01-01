import { SimulationDialog } from "./AcNodalDialog";
import type { AcTransferSettings, TransientSettings } from "../analysis";
import "./frequency.css";

type Mode = "s" | "y" | "z" | "h" | "impedance" | "transmission" | "reflection";
type Startup = TransientSettings["startingPoint"];
export type FrequencySettings = { sweep: AcTransferSettings } & (
  { kind: "network"; analyzer: string; mode: Mode; entry: number; reference: string; smith?: boolean } |
  { kind: "multisine"; source: string; amplitude: string; cycles: number; settling: string; startingPoint: Startup; impulseWidth: string | null }
);

export function FrequencyDialog({ kind, initial, sources, analyzers, busy, onCancel, onSubmit }: {
  kind: FrequencySettings["kind"]; initial?: FrequencySettings; sources: string[]; analyzers: string[]; busy: boolean;
  onCancel: () => void; onSubmit: (settings: FrequencySettings) => Promise<string | null>;
})
{
  return <SimulationDialog key={kind} view="FrequencyDialog" className="frequency-dialog"
    title={kind === "network" ? "Network Analysis" : "AC Multisine Analysis"}
    snapshot={{ kind, initial, sources, analyzers }} busy={busy} onCancel={onCancel} onSubmit={onSubmit} />;
}
