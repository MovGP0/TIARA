import { Rsx } from "../Rsx";
import type { Capture } from "../characteristics";
import { downloadCsv } from "../csv";

export function CharacteristicPlot({ capture }: { capture: Capture })
{
  type ExportCommand = { name: string; header: string; rows: (number | string)[][] };
  return <Rsx view="CharacteristicPlot" snapshot={capture}
    send={({ name, header, rows }: ExportCommand) => downloadCsv(name, header, rows)} />;
}
