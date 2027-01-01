import { Rsx } from "../../instruments/Rsx";
import { defaultTransient, type TransientSettings } from "../../analysis";
import type { SteadyStateDraft } from "../../steady-state-analysis/types";

interface Sampling { output: string; start: string; samples: number }
interface Series extends Sampling { baseFrequency: string; harmonics: number | null; format: "cosinePhase" | "complexPhase" | "sineCosine" | "rmsPhase" | "effectiveComponents" }
interface Spectrum extends Sampling { stop: string; mode: "spectrum" | "spectralDensity"; window: "uniform" | "hanning" | "flattop" | "blackman" | "hamming" | "bartlet"; phaseCorrection: boolean }

export type PeriodicSettings =
  | { kind: "fourierSeries"; transient?: TransientSettings | null; series?: Series }
  | { kind: "fourierSpectrum"; transient?: TransientSettings | null; spectrum?: Spectrum }
  | { kind: "steadyState"; steady?: SteadyStateDraft | null };

export interface Trace
{
  columns: string[];
  rows: (number | null)[][];
  start: number;
  stop: number;
  thdPercent: number | null;
}

export type PeriodicReport = PeriodicSettings & { outputs: string[]; result: Trace | null };

export const titles = { fourierSeries: "Fourier Series", fourierSpectrum: "Fourier Spectrum", steadyState: "Steady State Solver" };

export function initial(data: PeriodicReport)
{
  if (data.kind === "steadyState")
  {
    const steady: SteadyStateDraft = data.steady ?? { values: ["0", "10m", "20m", "1"], transientControl: "zeroInitialValues",
      drawExcitation: false, integrationMethod: "trapezoidal", integrationOrder: 2, method: "transient" };
    return { kind: data.kind, steady } as const;
  }
  const transient = data.transient ?? (data.result ? null : { ...defaultTransient, endDisplay: "1m" });
  if (data.kind === "fourierSeries")
  {
    const series: Series = data.series ?? { output: "", start: "", samples: 128, baseFrequency: "", harmonics: null, format: "cosinePhase" };
    return { kind: data.kind, transient, series } as const;
  }
  const spectrum: Spectrum = data.spectrum ?? { output: "", start: "", stop: "", samples: 4096,
    mode: "spectralDensity", window: "uniform", phaseCorrection: true };
  return { kind: data.kind, transient, spectrum } as const;
}

export type Draft = ReturnType<typeof initial>;

type PeriodicCommand =
  | { type: "FocusCommand" }
  | { type: "ChangeCommand"; group: "steady"; patch: Partial<SteadyStateDraft> }
  | { type: "ChangeCommand"; group: "transient"; patch: Partial<TransientSettings> }
  | { type: "ChangeCommand"; group: "series"; patch: Partial<Series> }
  | { type: "ChangeCommand"; group: "spectrum"; patch: Partial<Spectrum> };

export function Controls({ draft, outputs, change }: { draft: Draft; outputs: string[]; change: (draft: Draft) => void })
{
  function send(command: PeriodicCommand) {
    if (command.type === "FocusCommand") {
      const dialog = document.querySelector("dialog.netlist-periodic[open]");
      dialog?.querySelector<HTMLElement>("fieldset input, fieldset select")?.focus();
      return;
    }
    switch (command.group) {
      case "steady":
        if (draft.kind === "steadyState") change({ ...draft, steady: { ...draft.steady, ...command.patch } });
        break;
      case "transient":
        if (draft.kind !== "steadyState" && draft.transient)
          change({ ...draft, transient: { ...draft.transient, ...command.patch } });
        break;
      case "series":
        if (draft.kind === "fourierSeries") change({ ...draft, series: { ...draft.series, ...command.patch } });
        break;
      case "spectrum":
        if (draft.kind === "fourierSpectrum") change({ ...draft, spectrum: { ...draft.spectrum, ...command.patch } });
        break;
    }
  }
  return <Rsx view="PeriodicControls" snapshot={{ draft, outputs }} send={send} />;
}
