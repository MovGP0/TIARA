import { useEffect, useRef, useState } from "react";
import * as bridge from "../bridge";
import type { AnalysisStatus } from "../analysis";
import { sampleCounts } from "../fourier-series/types";
import type { SeriesSource } from "../fourier-series/types";
import { Dialog } from "../shared/Dialog";

const windows = [
  ["uniform", "Uniform"], ["hanning", "Hanning"], ["flattop", "Flattop"],
  ["blackman", "Blackman"], ["hamming", "Hamming"], ["bartlet", "Bartlet"],
] as const;
const modes = [["spectralDensity", "Spectral density"], ["spectrum", "Spectrum"]] as const;
const scales = [["linear", "Linear"], ["linearDb", "Linear-dB"], ["logarithmic", "Logarithmic"]] as const;
const diagrams = [
  ["complexAmplitude", "Complex Amplitude"], ["phase", "Phase"], ["real", "Real part"],
  ["imaginary", "Imaginary part"], ["energy", "Energy spectrum"], ["amplitude", "Amplitude"],
] as const;
const conditions = [
  ["calculateOperatingPoint", "Calculate operating point"],
  ["useInitialConditions", "Use initial conditions"],
  ["zeroInitialValues", "Zero initial values"],
] as const;
const numericFields = [
  ["startTime", "Sampling start time"],
  ["endTime", "Sampling end time"],
  ["minimumFrequency", "Minimum frequency"],
  ["maximumFrequency", "Maximum frequency"],
] as const;

export interface SpectrumSettings
{
  startTime: string;
  endTime: string;
  minimumFrequency: string;
  maximumFrequency: string;
  samples: string;
  window: typeof windows[number][0];
  mode: typeof modes[number][0];
  scale: typeof scales[number][0];
  referenceVoltage: string;
  phaseCorrection: boolean;
  diagrams: (typeof diagrams[number][0])[];
  output: string;
  startingPoint: typeof conditions[number][0];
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
  const [draft, setDraft] = useState<SpectrumSettings | null>(null);
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState("");
  const firstField = useRef<HTMLInputElement>(null);

  useEffect(() =>
  {
    let active = true;
    let session: string | null = null;
    void bridge.openFourierSpectrum(source).then((opened) =>
    {
      if (!active) { void bridge.cancelFourierSpectrum(opened.id).catch(() => {}); return; }
      session = opened.id;
      setInfo(opened);
      setDraft(opened.settings);
      setBusy(false);
    }).catch((reason) => { if (active) { setError(String(reason)); setBusy(false); } });
    return () =>
    {
      active = false;
      if (session) { void bridge.cancelFourierSpectrum(session).catch(() => {}); }
    };
  }, []);
  useEffect(() => { if (info) { firstField.current?.focus(); } }, [info]);

  function change(update: Partial<SpectrumSettings>)
  {
    setDraft((current) => current && { ...current, ...update });
    setError("");
  }

  function run()
  {
    if (!info || !draft || busy) { return; }
    setBusy(true);
    setError("");
    void bridge.runFourierSpectrum(info.id, draft).then(onResult)
      .catch((reason) => setError(String(reason))).finally(() => setBusy(false));
  }

  return <Dialog title="Frequency Spectrum" busy={busy} error={error} helpAvailable={helpAvailable}
    onCancel={onClose} onHelp={() => { void onHelp().catch((reason) => setError(String(reason))); }}
    onSubmit={run} submitDisabled={!draft} submitLabel="Run">
    {info?.sourceName && <p className="presentation-hint">Source: {info.sourceName}</p>}
    {draft && <>
      {numericFields.map(([name, label]) => <label className="dialog-field" key={name}>{label}
        <input ref={name === "startTime" ? firstField : undefined} value={draft[name]} maxLength={256} placeholder={name === "maximumFrequency" ? "Nyquist" : undefined}
          onChange={(event) => change({ [name]: event.target.value })} />
      </label>)}
      <label className="dialog-field">Number of samples<select aria-label="Number of samples" value={draft.samples}
        onChange={(event) => change({ samples: event.target.value })}>{sampleCounts.map((count) => <option key={count}>{count}</option>)}</select></label>
      <label className="dialog-field">Window function<select aria-label="Window function" value={draft.window}
        onChange={(event) => change({ window: event.target.value as SpectrumSettings["window"] })}>
        {windows.map(([value, name]) => <option key={value} value={value}>{name}</option>)}</select></label>
      <label className="dialog-field">Output<select aria-label="Output" disabled={!!source} value={draft.output} onChange={(event) => change({ output: event.target.value })}>
        {!source && <option value="">All</option>}{info?.outputs.map((name) => <option key={name}>{name}</option>)}</select></label>
      <label className="dialog-field">Scale<select aria-label="Scale" value={draft.scale}
        onChange={(event) => change({ scale: event.target.value as SpectrumSettings["scale"] })}>
        {scales.map(([value, name]) => <option key={value} value={value}>{name}</option>)}</select></label>
      <label className="dialog-field">Reference voltage<input value={draft.referenceVoltage} maxLength={256}
        disabled={draft.scale !== "linearDb"} onChange={(event) => change({ referenceVoltage: event.target.value })} /></label>
      <label><input type="checkbox" checked={draft.phaseCorrection} onChange={(event) => change({ phaseCorrection: event.target.checked })} />Phase correction</label>
      <fieldset className="dialog-options"><legend>Mode</legend>
        {modes.map(([value, label]) => <label key={value}><input type="radio" name="spectrum-mode" checked={draft.mode === value}
          onChange={() => change({ mode: value })} />{label}</label>)}
      </fieldset>
      <fieldset className="dialog-options"><legend>Diagrams</legend>
        {diagrams.map(([value, label]) => <label key={value}><input type="checkbox" checked={draft.diagrams.includes(value)}
          onChange={(event) => change({ diagrams: event.target.checked ? [...draft.diagrams, value] : draft.diagrams.filter((item) => item !== value) })} />{label}</label>)}
      </fieldset>
      <fieldset className="dialog-options" disabled={!!source}><legend>Transient initial condition</legend>
        {conditions.map(([value, label]) => <label key={value}><input type="radio" name="spectrum-initial" checked={draft.startingPoint === value}
          onChange={() => change({ startingPoint: value })} />{label}</label>)}
      </fieldset>
    </>}
  </Dialog>;
}
