import { useEffect, useRef, useState } from "react";
import * as bridge from "../bridge";
import type { AnalysisStatus } from "../analysis";
import { Dialog } from "../shared/Dialog";
import type { SeriesCalculation, SeriesDialogInfo, SeriesSettings, SeriesSource } from "./types";
import { formats, sampleCounts } from "./types";

export function FourierSeriesDialog({ source, helpAvailable, onHelp, onClose, onDraw }: { source?: SeriesSource; helpAvailable: boolean; onHelp: () => Promise<void>; onClose: () => void; onDraw: (status: AnalysisStatus) => void })
{
  const [info, setInfo] = useState<SeriesDialogInfo | null>(null);
  const [draft, setDraft] = useState<SeriesSettings | null>(null);
  const [calculation, setCalculation] = useState<SeriesCalculation | null>(null);
  const [busy, setBusy] = useState(true); const [error, setError] = useState("");
  const [page, setPage] = useState(0); const owner = useRef<string | null>(null);
  const field = useRef<HTMLInputElement>(null);
  useEffect(() =>
  {
    let current = true;
    void bridge.openFourierSeries(source).then((opened) =>
    {
      if (!current) { void bridge.cancelFourierSeries(opened.id).catch(() => {}); return; }
      owner.current = opened.id; setInfo(opened); setDraft(opened.settings); setBusy(false);
    }).catch((reason) => { if (current) { setError(String(reason)); setBusy(false); } });
    return () => { current = false; if (owner.current) { void bridge.cancelFourierSeries(owner.current).catch(() => {}); } };
  }, []);
  useEffect(() => { if (info) { field.current?.focus(); } }, [info]);
  function change(update: Partial<SeriesSettings>) { setDraft({ ...draft!, ...update }); setCalculation(null); setError(""); setPage(0); }
  function calculate()
  {
    if (!info || !draft || !info.outputs.length || busy) { return; }
    setBusy(true); setError(""); setCalculation(null);
    void bridge.calculateFourierSeries(info.id, draft).then((result) => { setCalculation(result); setPage(0); }).catch((reason) => setError(String(reason))).finally(() => setBusy(false));
  }
  function draw()
  {
    if (!info || !calculation || busy) { return; }
    setBusy(true); setError("");
    void bridge.drawFourierSeries(info.id, calculation.id).then(onDraw).catch((reason) => { setError(String(reason)); setCalculation(null); }).finally(() => setBusy(false));
  }
  return <Dialog title="Fourier Series" busy={busy} error={error} helpAvailable={helpAvailable} onCancel={onClose} submitLabel="Calculate" submitDisabled={!info?.outputs.length || !draft}
    onHelp={() => { void onHelp().catch((reason) => setError(String(reason))); }} onSubmit={calculate}
    actions={<button type="button" disabled={busy || !calculation} onClick={draw}>Draw</button>}>
    {info?.sourceName && <p className="presentation-hint">Source: {info.sourceName}</p>}
    {draft && <>
      <label className="dialog-field">Sampling start time<input ref={field} value={draft.startTime} maxLength={256} onChange={(event) => change({ startTime: event.target.value })} /></label>
      <label className="dialog-field">Base frequency<input value={draft.baseFrequency} maxLength={256} onChange={(event) => change({ baseFrequency: event.target.value })} /></label>
      <label className="dialog-field">Number of samples<select aria-label="Number of samples" value={draft.samples} onChange={(event) => change({ samples: event.target.value })}>{sampleCounts.map((count) => <option key={count}>{count}</option>)}</select></label>
      <label className="dialog-field">Number of harmonics<input value={draft.harmonics} maxLength={16} onChange={(event) => change({ harmonics: event.target.value })} /></label>
      <label className="dialog-field">Format<select aria-label="Format" value={draft.format} onChange={(event) => change({ format: event.target.value as SeriesSettings["format"] })}>{formats.map(([value, label]) => <option key={value} value={value}>{label}</option>)}</select></label>
      <label className="dialog-field">Output<select aria-label="Output" disabled={!!info?.sourceName} value={draft.output} onChange={(event) => change({ output: event.target.value })}>{info?.outputs.map((output) => <option key={output}>{output}</option>)}</select></label>
      {!info?.outputs.length && <p>No transient outputs are available.</p>}
      <fieldset className="dialog-options" disabled={!!info?.sourceName}><legend>Transient initial condition</legend>{([['calculateOperatingPoint', 'Calculate operating point'], ['useInitialConditions', 'Use initial conditions'], ['zeroInitialValues', 'Zero initial values']] as const).map(([value, caption]) => <label key={value}><input type="radio" name="fourier-initial" checked={draft.startingPoint === value} onChange={() => change({ startingPoint: value })} />{caption}</label>)}</fieldset>
    </>}
    {calculation && <section className="fourier-coefficients" aria-label="Fourier coefficients"><h3>Fourier coefficients</h3>
      <table><thead><tr><th>Harmonic</th>{calculation.columns.map((heading, index) => <th key={index}>{heading}</th>)}</tr></thead>
        <tbody>{calculation.rows.slice(page * 100, (page + 1) * 100).map((row) => <tr key={row.harmonic}><th title={`Frequency: ${row.frequency} Hz`}>{row.harmonic}</th>{row.values.map((value, index) => <td key={index} title={value === null ? "Undefined" : String(value)}>{value === null ? "—" : value.toPrecision(7)}</td>)}</tr>)}</tbody></table>
      {calculation.rows.length > 100 && <div className="table-pages"><button type="button" disabled={page === 0} onClick={() => setPage(page - 1)}>Previous coefficients</button><span>{page * 100 + 1}–{Math.min((page + 1) * 100, calculation.rows.length)} of {calculation.rows.length}</span><button type="button" disabled={(page + 1) * 100 >= calculation.rows.length} onClick={() => setPage(page + 1)}>Next coefficients</button></div>}
      <p>Harmonic distortion : <output>{calculation.thdPercent === null ? "—" : `${calculation.thdPercent.toPrecision(5)}%`}</output></p>
    </section>}
  </Dialog>;
}
