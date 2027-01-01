import type { TransientSettings } from "../analysis";
import { SimulationDialog } from "../ac-nodal-analysis/AcNodalDialog";
import { Rsx } from "../instruments/Rsx";

interface Props
{
  settings: TransientSettings; busy: boolean; helpAvailable: boolean;
  onSubmit: (settings: TransientSettings) => Promise<string | null>; onCancel: () => void; onHelp: () => void;
}

export function TransientDialog({ settings, ...props }: Props)
{
  return <SimulationDialog view="TransientDialog" title="Transient Analysis" snapshot={{ settings }} {...props} />;
}

export function TransientFields({ draft, change }: { draft: TransientSettings; change: (update: Partial<TransientSettings>) => void })
{
  return <Rsx<TransientSettings> view="TransientFields" snapshot={draft}
    send={next => change({ maxStep: undefined, integration: undefined, ...next })} />;
}
