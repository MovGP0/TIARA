import { useEffect, useState } from "react";
import * as bridge from "../bridge";
import type { AnalysisStatus } from "../analysis";
import { SimulationDialog } from "../ac-nodal-analysis/AcNodalDialog";
import type { SeriesCalculation, SeriesDialogInfo, SeriesSettings, SeriesSource } from "./types";
import { formats, sampleCounts } from "./types";

export function FourierSeriesDialog({ source, helpAvailable, onHelp, onClose, onDraw }: {
  source?: SeriesSource; helpAvailable: boolean; onHelp: () => Promise<void>; onClose: () => void; onDraw: (status: AnalysisStatus) => void;
})
{
  const [info, setInfo] = useState<SeriesDialogInfo | null>(null);
  const [calculation, setCalculation] = useState<SeriesCalculation | null>(null);
  const [busy, setBusy] = useState(true);
  const [openingError, setOpeningError] = useState("");
  useEffect(() => {
    let current = true;
    let owner: string | undefined;
    void bridge.openFourierSeries(source).then(opened => {
      if (!current) { void bridge.cancelFourierSeries(opened.id).catch(() => {}); return; }
      owner = opened.id;
      setInfo(opened);
      setBusy(false);
    }).catch(reason => { if (current) { setOpeningError(String(reason)); setBusy(false); } });
    return () => { current = false; if (owner) { void bridge.cancelFourierSeries(owner).catch(() => {}); } };
  }, []);

  async function calculate(settings: SeriesSettings)
  {
    if (!info) { return; }
    setBusy(true);
    setCalculation(null);
    try { setCalculation(await bridge.calculateFourierSeries(info.id, settings)); }
    finally { setBusy(false); }
  }
  async function draw(id: string)
  {
    if (!info) { return; }
    setBusy(true);
    try { onDraw(await bridge.drawFourierSeries(info.id, id)); }
    catch (reason) { setCalculation(null); throw reason; }
    finally { setBusy(false); }
  }
  return <SimulationDialog key={info?.id ?? "opening"} view="FourierSeriesDialog" title="Fourier Series"
    snapshot={{ info, calculation, formats, sampleCounts, openingError }} helpAvailable={helpAvailable} busy={busy}
    onHelp={onHelp} onCancel={onClose} onSubmit={calculate} onDraw={draw} />;
}
