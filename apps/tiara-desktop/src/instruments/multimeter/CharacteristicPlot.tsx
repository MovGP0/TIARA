import { Rsx } from "../Rsx";
import { axes, type Capture } from "../characteristics";
import { downloadCsv } from "../csv";

function exportSweep({ request: r, curves }: Capture)
{
  const { x, y } = axes[r.mode];
  const bias = r.mode === "output" ? "IB_A" : "VCE_V";
  downloadCsv(`${r.device}-${r.mode}.csv`,
    "device,mode,temperature_C," + (r.device === "diode" ? "" : bias + ",") +
    `${x}_V,${y}_A,IS_A,N,BF,XTB,VAF_V`, curves.flatMap(curve => curve.samples.map(([v, i]) =>
      [r.device, r.mode, curve.temperatureC, ...(curve.bias === null ? [] : [curve.bias]), v, i,
        r.saturationA, r.emission, ...(r.device === "diode" ? ["", "", ""] : [r.beta, r.betaExponent, r.earlyV])])));
}

export function CharacteristicPlot({ capture }: { capture: Capture })
{
  return <Rsx view="CharacteristicPlot" snapshot={capture} send={() => exportSweep(capture)} />;
}
