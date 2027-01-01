import { SimulationDialog } from "../ac-nodal-analysis/AcNodalDialog";
import { Rsx } from "../instruments/Rsx";
import type { NoiseDialogInfo, NoiseSettings } from "./types";

export function NoiseFields({ settings, change }: { settings: NoiseSettings; change: (update: Partial<NoiseSettings>) => void })
{
  return <Rsx view="NoiseFields" snapshot={settings} send={change} />;
}

interface Props
{
  info: NoiseDialogInfo; busy: boolean;
  onSubmit: (draft: NoiseSettings) => Promise<void>; onCancel: () => void; onHelp: () => void;
}

export function NoiseAnalysisDialog({ info, ...props }: Props)
{
  return <SimulationDialog key={info.session} view="NoiseAnalysisDialog" title="Noise Analysis"
    snapshot={{ settings: info.settings }} helpAvailable={info.helpAvailable} {...props} />;
}
