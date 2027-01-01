import { useEffect, useRef, useState } from "react";
import * as bridge from "../bridge";
import type { AnalysisStatus } from "../analysis";
import { sampleCounts } from "../fourier-series/types";
import type { SeriesSource } from "../fourier-series/types";
import { Rsx } from "../instruments/Rsx";
import { SetupModal } from "../analysis-mode/AnalysisModeDialog";

export interface SpectrumSettings
{
  startTime: string;
  endTime: string;
  minimumFrequency: string;
  maximumFrequency: string;
  samples: string;
  window: "uniform" | "hanning" | "flattop" | "blackman" | "hamming" | "bartlet";
  mode: "spectralDensity" | "spectrum";
  scale: "linear" | "linearDb" | "logarithmic";
  referenceVoltage: string;
  phaseCorrection: boolean;
  diagrams: ("complexAmplitude" | "phase" | "real" | "imaginary" | "energy" | "amplitude")[];
  output: string;
  startingPoint: "calculateOperatingPoint" | "useInitialConditions" | "zeroInitialValues";
}

export interface SpectrumDialogInfo { id: string; settings: SpectrumSettings; outputs: string[]; sourceName?: string | null }

interface Props
{
  source?: SeriesSource;
  helpAvailable: boolean;
  onHelp: () => Promise<void>;
  onClose: () => void;
  onResult: (status: AnalysisStatus) => void;
}

export function FrequencySpectrumDialog({ source, helpAvailable, onHelp, onClose, onResult }: Props)
{
  const [info, setInfo] = useState<SpectrumDialogInfo | null>(null);
  const [busy, setBusy] = useState(true);
  const [failure, setFailure] = useState({ attempt: 0, message: "" });
  const running = useRef(false);
  function fail(reason: unknown) {
    setFailure(previous => ({ attempt: previous.attempt + 1, message: String(reason) }));
  }

  useEffect(() =>
  {
    let active = true;
    let session: string | null = null;
    void bridge.openFourierSpectrum(source).then((opened) =>
    {
      if (!active) { void bridge.cancelFourierSpectrum(opened.id).catch(() => {}); return; }
      session = opened.id;
      setInfo(opened);
      setBusy(false);
    }).catch((reason) => { if (active) { fail(reason); setBusy(false); } });
    return () =>
    {
      active = false;
      if (session) { void bridge.cancelFourierSpectrum(session).catch(() => {}); }
    };
  }, []);

  async function send(command: "Cancel" | "Help" | { Run: SpectrumSettings })
  {
    if (busy || running.current) { return; }
    if (command === "Cancel") { onClose(); return; }
    if (command === "Help") { await onHelp().catch(fail); return; }
    if (!info) { return; }
    running.current = true;
    setBusy(true);
    try { onResult(await bridge.runFourierSpectrum(info.id, command.Run)); }
    catch (reason) { fail(reason); }
    finally { running.current = false; setBusy(false); }
  }

  return <SetupModal title="Frequency Spectrum" busy={busy}>
    <Rsx key={info?.id ?? "opening"} view="FrequencySpectrumDialog"
      snapshot={{ info, fixed: !!source, sampleCounts, helpAvailable, busy, failure }} send={send} />
  </SetupModal>;
}
