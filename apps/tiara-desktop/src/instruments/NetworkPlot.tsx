import { Rsx } from "./Rsx";
import { bounds, type Network, type NetworkSettings } from "./networkTypes";
import type { MemoryView } from "./NetworkControls";

export function NetworkPlot({ panel, settings, memoryView }: { panel?: Network; settings: NetworkSettings; memoryView: MemoryView })
{
  const { startHz, stopHz } = bounds(settings);
  return <Rsx view="NetworkPlot" snapshot={{
    settings, start: startHz, stop: stopHz, segmented: !!settings.segments?.length,
    trace: panel?.trace, limits: panel?.limits, calibration: panel?.calibration?.active,
    markers: panel?.markers, processing: panel?.processing, memoryView,
  }} />;
}
