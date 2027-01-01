import type { DcTransferSettings, SweepSettings } from "../analysis";
import { SimulationDialog } from "../ac-nodal-analysis/AcNodalDialog";
import { Rsx } from "../instruments/Rsx";

interface Props
{
  settings: DcTransferSettings; initialTab: number; sources: string[]; busy: boolean; helpAvailable: boolean;
  onSubmit: (settings: DcTransferSettings, tab: number) => Promise<string | null>; onCancel: () => void; onHelp: () => void;
}

export function DcTransferDialog({ settings, initialTab, sources, onSubmit, ...props }: Props)
{
  return <SimulationDialog<[DcTransferSettings, number]> view="DcTransferDialog" title="DC Transfer Characteristic"
    snapshot={{ settings, initialTab, sources }} onSubmit={([draft, tab]) => onSubmit(draft, tab)} {...props} />;
}

export function DcSweepFields({ sweep, nested, sources, change, batch = false }: {
  sweep: SweepSettings; nested: boolean; sources: string[]; change: (update: Partial<SweepSettings>) => void; batch?: boolean;
})
{
  return <Rsx view="DcSweepFields" snapshot={{ sweep, nested, sources, batch }} send={change} />;
}
