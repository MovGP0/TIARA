import type { AcTransferSettings } from "../analysis";
import { SimulationDialog } from "../ac-nodal-analysis/AcNodalDialog";
import { Rsx } from "../instruments/Rsx";

interface Props
{
  loopGainAvailable?: boolean; settings: AcTransferSettings; busy: boolean; helpAvailable: boolean;
  onSubmit: (settings: AcTransferSettings) => Promise<string | null>; onCancel: () => void; onHelp: () => void;
}

export function AcTransferDialog({ loopGainAvailable = true, settings, ...props }: Props)
{
  return <SimulationDialog view="AcTransferDialog" title="AC Transfer Characteristic"
    snapshot={{ settings, loopGainAvailable }} {...props} />;
}

export function AcTransferFields({ draft, change, loopGainAvailable = false, normalizePoints = false }: {
  loopGainAvailable?: boolean; draft: AcTransferSettings; change: (update: Partial<AcTransferSettings>) => void; normalizePoints?: boolean;
})
{
  return <Rsx view="AcTransferFields" snapshot={{ settings: draft, loopGainAvailable, normalizePoints }} send={change} />;
}
