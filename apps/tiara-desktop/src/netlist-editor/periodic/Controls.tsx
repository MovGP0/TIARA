import { defaultTransient, type TransientSettings } from "../../analysis";
import type { SteadyStateDraft } from "../../steady-state-analysis/types";

const formats = {
  cosinePhase: "Amplitude and phase", complexPhase: "Complex magnitude and phase",
  sineCosine: "Cosine and sine", rmsPhase: "RMS and phase", effectiveComponents: "RMS cosine and sine"
};
const windows = { uniform: "Uniform", hanning: "Hanning", flattop: "Flattop", blackman: "Blackman", hamming: "Hamming", bartlet: "Bartlett" };

interface Sampling { output: string; start: string; samples: number }
interface Series extends Sampling { baseFrequency: string; harmonics: number | null; format: keyof typeof formats }
interface Spectrum extends Sampling { stop: string; mode: "spectrum" | "spectralDensity"; window: keyof typeof windows; phaseCorrection: boolean }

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

function Startup({ value, change }: { value: TransientSettings["startingPoint"]; change: (value: TransientSettings["startingPoint"]) => void })
{
  return <label>Initial state<select value={value} onChange={event => change(event.target.value as typeof value)}>
    <option value="calculateOperatingPoint">Operating point</option>
    <option value="useInitialConditions">Saved initial conditions</option>
    <option value="zeroInitialValues">Zero initial values</option>
  </select></label>;
}

function SteadyFields({ steady, change }: { steady: SteadyStateDraft; change: (fields: Partial<SteadyStateDraft>) => void })
{
  return <>
    {["Start display (s)", "Max searching time (s)", "Final checking time (s)", "Final accuracy (%)"].map((caption, i) =>
      <label key={caption}>{caption}<input required value={steady.values[i]} onChange={event =>
      {
        const values: SteadyStateDraft["values"] = [...steady.values];
        values[i] = event.target.value;
        change({ values });
      }} /></label>)}
    <Startup value={steady.transientControl} change={transientControl => change({ transientControl })} />
    <label>Integration<select value={steady.integrationMethod} onChange={event =>
      change({ integrationMethod: event.target.value as SteadyStateDraft["integrationMethod"], integrationOrder: Math.min(steady.integrationOrder, 2) })}>
      <option value="trapezoidal">Trapezoidal</option>
      <option value="gear">Gear</option>
    </select></label>
    <label>Order<select value={steady.integrationOrder} onChange={event => change({ integrationOrder: Number(event.target.value) })}>
      {(steady.integrationMethod === "trapezoidal" ? [1, 2] : [1, 2, 3, 4, 5, 6]).map(i => <option key={i}>{i}</option>)}
    </select></label>
    <label>Iteration limit<input type="number" min={0} required value={steady.options?.values[6] ?? "0"}
      onChange={event => change({ options: { values: ["0", "0", "0", "0", "0", "0", event.target.value] } })} /></label>
    <label><input type="checkbox" checked={steady.drawExcitation} onChange={event => change({ drawExcitation: event.target.checked })} /> Draw excitation</label>
    <small>Transient iteration requires constant sources and a positive RLC network with storage. Use 0 for the default iteration limit.</small>
  </>;
}

export function Controls({ draft, outputs, change }: { draft: Draft; outputs: string[]; change: (draft: Draft) => void })
{
  if (draft.kind === "steadyState")
  {
    return <SteadyFields steady={draft.steady} change={fields => change({ ...draft, steady: { ...draft.steady, ...fields } })} />;
  }
  const { transient } = draft;
  const series = draft.kind === "fourierSeries" ? draft.series : null;
  const spectrum = draft.kind === "fourierSpectrum" ? draft.spectrum : null;
  const sampling = draft.kind === "fourierSeries" ? draft.series : draft.spectrum;
  const set = (fields: Partial<Series & Spectrum>) => change(draft.kind === "fourierSeries"
    ? { ...draft, series: { ...draft.series, ...fields } }
    : { ...draft, spectrum: { ...draft.spectrum, ...fields } });
  return <>
    {transient && <>
      <label>Transient start (s)<input required value={transient.startDisplay}
        onChange={event => change({ ...draft, transient: { ...transient, startDisplay: event.target.value } })} /></label>
      <label>Transient end (s)<input required value={transient.endDisplay}
        onChange={event => change({ ...draft, transient: { ...transient, endDisplay: event.target.value } })} /></label>
      <Startup value={transient.startingPoint} change={startingPoint => change({ ...draft, transient: { ...transient, startingPoint } })} />
    </>}
    <label>Output<select value={sampling.output} onChange={event => set({ output: event.target.value })}>
      {!outputs.length && <option value="">First available signal</option>}
      {outputs.map(name => <option key={name}>{name}</option>)}
    </select></label>
    <label>Sample count<select value={sampling.samples} onChange={event => set({ samples: Number(event.target.value) })}>
      {Array.from({ length: 10 }, (_, i) => <option key={i}>{128 * 2 ** i}</option>)}
    </select></label>
    <label>Window start (s)<input placeholder="First sample" value={sampling.start} onChange={event => set({ start: event.target.value })} /></label>
    {series && <>
      <label>Base frequency (Hz)<input placeholder="One full interval" value={series.baseFrequency}
        onChange={event => set({ baseFrequency: event.target.value })} /></label>
      <label>Last harmonic<input type="number" min={1} max={sampling.samples / 2} placeholder="Nyquist" value={series.harmonics ?? ""}
        onChange={event => set({ harmonics: event.target.value ? Number(event.target.value) : null })} /></label>
      <label>Coefficients<select value={series.format} onChange={event => set({ format: event.target.value as Series["format"] })}>
        {Object.entries(formats).map(([key, name]) => <option key={key} value={key}>{name}</option>)}
      </select></label>
    </>}
    {spectrum && <>
      <label>Window end (s)<input placeholder="Last sample" value={spectrum.stop} onChange={event => set({ stop: event.target.value })} /></label>
      <label>FFT window<select value={spectrum.window} onChange={event => set({ window: event.target.value as Spectrum["window"] })}>
        {Object.entries(windows).map(([key, name]) => <option key={key} value={key}>{name}</option>)}
      </select></label>
      <label>Scaling<select value={spectrum.mode} onChange={event => set({ mode: event.target.value as Spectrum["mode"] })}>
        <option value="spectralDensity">Spectral density</option><option value="spectrum">Spectrum</option>
      </select></label>
      <label><input type="checkbox" checked={spectrum.phaseCorrection} onChange={event => set({ phaseCorrection: event.target.checked })} /> Phase correction</label>
    </>}
    <small>{transient ? "Transient settings apply to this run only." : "Timing follows the edited .TRAN directive."} The FFT resamples the interval and excludes its endpoint.</small>
  </>;
}
