import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { chooseAxisFont, openPwlSignal, previewComponentSignal, pwlSignalOptions, savePwlSignal } from "../bridge";
import type { PwlOptions } from "../bridge";
import { fontStyle } from "../analysis-results/axes";
import type { AxisFont } from "../analysis-results/axes";
import { Dialog } from "../shared/Dialog";
import { ObjectMenu } from "../shared/ObjectMenu";
import type { ObjectMenuPosition } from "../shared/ObjectMenu";
import type { GeneratorPreview, GeneratorSignal, GeneratorSignalKind } from "../types";
import { SignalFontDialog } from "./SignalFontDialog";
import { PwlOptionsDialog } from "./PwlOptionsDialog";
import { InterpreterSignalDialog, initialSignalProgram } from "./InterpreterSignalDialog";
import { WavSignalFields } from "./WavSignalFields";
import "./signal-editor.css";

type Field = [label: string, unit: "level" | "s" | "Hz" | "°"];
const amplitude: Field = ["Amplitude", "level"];
const frequency: Field = ["Frequency", "Hz"];
const phase: Field = ["Phase", "°"];
const periodic = [amplitude, frequency, phase];
export const signalShapes: Record<GeneratorSignalKind, { label: string; fields: Field[]; defaults: string[] }> = {
  pulse: { label: "Pulse", fields: [amplitude, ["Width", "s"]], defaults: ["1", "1m"] },
  unitStep: { label: "Unit step", fields: [amplitude, ["Time shift", "s"]], defaults: ["1", "0"] },
  trapezoidal: { label: "General trapezoidal", fields: [
    ["Amplitude 1", "level"], ["Amplitude 2", "level"],
    ...Array.from({ length: 6 }, (_, index): Field => [`Interval ${index + 1}`, "s"]), ["Time shift", "s"]
  ], defaults: ["1", "-1", "1m", "2m", "1m", "1m", "2m", "1m", "0"] },
  sine: { label: "Sine", fields: periodic, defaults: ["1", "50", "0"] },
  square: { label: "Square", fields: [amplitude, frequency, ["Rise/fall time", "s"]], defaults: ["1", "50", "0"] },
  triangle: { label: "Triangle", fields: [amplitude, frequency], defaults: ["1", "50"] },
  cosine: { label: "Cosine", fields: periodic, defaults: ["1", "50", "0"] },
  program: { label: "Interpreter program", fields: [],
    defaults: [initialSignalProgram.source, initialSignalProgram.end, initialSignalProgram.subdivisions] },
  piecewiseLinear: { label: "Piecewise linear", fields: [], defaults: ["0 0\n1m 1\n2m 0\n", "0"] },
  wav: { label: "WAV file", fields: [], defaults: ["", "1", "0", "0", "0", "0"] },
  noise: { label: "Noise", fields: [], defaults: ["0", "1", "1u", "10MEG"] }
};
const defaultSignals = Object.fromEntries(Object.entries(signalShapes).map(([kind, { defaults }]) => [kind, { kind, values: defaults }])) as Record<GeneratorSignalKind, GeneratorSignal>;

interface Props {
  session: string; bias: string; initial: GeneratorSignal; unit: "V" | "A"; helpAvailable: boolean;
  onAccept: (signal: GeneratorSignal) => void; onCancel: () => void; onHelp: () => void;
}

type PreviewResult = { draft: GeneratorSignal } & ({ preview: GeneratorPreview } | { error: string });

export function SignalEditorDialog({ session, bias, initial, unit, helpAvailable, onAccept, onCancel, onHelp }: Props)
{
  const [kind, setKind] = useState(initial.kind);
  const [drafts, setDrafts] = useState<Partial<Record<GeneratorSignalKind, GeneratorSignal>>>({ [initial.kind]: initial });
  const [result, setResult] = useState<PreviewResult>();
  const [pwlFile, setPwlFile] = useState({
    name: "",
    text: initial.kind === "piecewiseLinear" ? initial.values[0] : defaultSignals.piecewiseLinear.values[0],
    repeat: initial.kind === "piecewiseLinear" ? initial.values[1] : "0"
  });
  const [fileBusy, setFileBusy] = useState(false);
  const [fileError, setFileError] = useState("");
  const [confirmNew, setConfirmNew] = useState(false);
  const [editingProgram, setEditingProgram] = useState(false);
  const [program, setProgram] = useState(initialSignalProgram);
  const [options, setOptions] = useState<PwlOptions>();
  const source = useRef<HTMLTextAreaElement>(null);
  const [menu, setMenu] = useState<ObjectMenuPosition>();
  const [sourceFont, setSourceFont] = useState<AxisFont>({
    family: "Consolas", sizePoints: 10, bold: false, italic: false, underline: false, strikeout: false, color: null
  });
  const [fontBusy, setFontBusy] = useState(false);
  const [fontError, setFontError] = useState("");
  const restoreSourceFocus = useRef(false);
  const draft = drafts[kind] ?? defaultSignals[kind];
  const pwl = drafts.piecewiseLinear ?? defaultSignals.piecewiseLinear;
  const pwlChanged = pwl.values[0] !== pwlFile.text || pwl.values[1] !== pwlFile.repeat;
  const current = result?.draft === draft ? result : undefined;
  const preview = current && "preview" in current ? current.preview : undefined;

  useLayoutEffect(() =>
  {
    if (restoreSourceFocus.current && !fontBusy && !fontError && !options)
    {
      restoreSourceFocus.current = false;
      source.current?.focus();
    }
  }, [fontBusy, fontError, options]);

  useEffect(() =>
  {
    let active = true;
    const timer = window.setTimeout(() =>
    {
      void previewComponentSignal(session, bias, draft).then(
        (preview) => { if (active) { setResult({ draft, preview }); } },
        (reason) => { if (active) { setResult({ draft, error: String(reason) }); } }
      );
    }, 100);
    return () => { active = false; window.clearTimeout(timer); };
  }, [session, bias, draft]);

  function setPwl(text: string, repeat: string)
  {
    setDrafts((previous) => ({ ...previous, piecewiseLinear: { kind: "piecewiseLinear", values: [text, repeat] } }));
    setFileError("");
  }

  function setProgramDraft(values: string[])
  {
    setDrafts(previous => ({ ...previous, program: { kind: "program", values } }));
  }

  function openProgram()
  {
    if (kind === "program")
    {
      const [source, end, subdivisions] = draft.values;
      setProgram({ source, start: "0", end, subdivisions });
    }
    setEditingProgram(true);
  }

  function newPwl()
  {
    setPwl("", "0");
    setPwlFile({ name: "", text: "", repeat: "0" });
    setConfirmNew(false);
  }

  async function loadPwl()
  {
    setFileBusy(true);
    setFileError("");
    try
    {
      const file = await openPwlSignal(session);
      if (file) { setPwl(file.text, "0"); setPwlFile({ ...file, repeat: "0" }); }
    }
    catch (why) { setFileError(String(why)); }
    finally { setFileBusy(false); }
  }

  async function savePwl(saveAs: boolean, startNew = false)
  {
    if (!saveAs && pwlFile.name && !pwlChanged) { return; }
    setFileBusy(true);
    setFileError("");
    try
    {
      const name = await savePwlSignal(session, pwl.values[0], saveAs || !pwlFile.name, Number(pwl.values[1]) > 0);
      if (name)
      {
        if (startNew) { newPwl(); }
        else { setPwlFile({ name, text: pwl.values[0], repeat: pwl.values[1] }); }
      }
    }
    catch (why) { setFileError(String(why)); }
    finally { setFileBusy(false); }
  }

  function requestNew()
  {
    if (pwlChanged) { setConfirmNew(true); }
    else { newPwl(); }
  }

  async function openOptions()
  {
    setFileBusy(true);
    try { setOptions(await pwlSignalOptions(pwl.values[0], null)); }
    catch (why) { setFileError(String(why)); }
    finally { setFileBusy(false); }
  }

  // FUN_01127440 edits presentation only. In particular, keep the same
  // waveform draft so the preview and file checkpoints remain current.
  async function setFont()
  {
    const editor = source.current;
    if (!editor || fileBusy || confirmNew || restoreSourceFocus.current) { return; }
    restoreSourceFocus.current = true;
    setFontBusy(true);
    try
    {
      const selected = await chooseAxisFont(sourceFont, getComputedStyle(editor).getPropertyValue("--text").trim());
      if (selected) { setSourceFont(selected); }
    }
    catch (why) { setFontError(String(why)); }
    finally { setFontBusy(false); }
  }

  return <><Dialog title="Signal Editor" className="signal-editor" busy={fileBusy || fontBusy} submitDisabled={!preview || confirmNew}
    error={(["piecewiseLinear", "wav"].includes(kind) && fileError) || (current && "error" in current ? current.error : "")}
    onCancel={() => { if (confirmNew) { setConfirmNew(false); } else { onCancel(); } }} onSubmit={() => onAccept(draft)}
    helpAvailable={helpAvailable} onHelp={onHelp} initialFocus="select" onKeyDown={(event) =>
    {
      if (kind !== "piecewiseLinear" || fileBusy || fontBusy || confirmNew || !(event.ctrlKey || event.metaKey)) { return; }
      const key = event.key.toLowerCase();
      if (key === "n") { requestNew(); }
      if (key === "o") { void loadPwl(); }
      if (key === "s") { void savePwl(event.shiftKey); }
    }}>
    <div className="signal-shape">
      <label className="dialog-field">Waveform
        <select value={kind} onChange={(event) => { setFileError(""); setConfirmNew(false); setKind(event.target.value as GeneratorSignalKind); }}>
          {Object.entries(signalShapes).map(([value, shape]) => <option key={value} value={value}>{shape.label}</option>)}
        </select>
      </label>
      <button type="button" disabled={confirmNew} onClick={openProgram}>User defined…</button>
    </div>
    <div className="signal-preview" aria-busy={!current}>
      {preview ? <PreviewPlot preview={preview} /> : <p role="status">{current ? "Preview unavailable" : "Updating preview…"}</p>}
    </div>
    {kind === "program" ? <ProgramFields values={draft.values} onChange={setProgramDraft} />
      : kind === "noise" ? <NoiseFields signal={draft} unit={unit}
      onChange={(signal) => setDrafts((previous) => ({ ...previous, noise: signal }))} />
      : kind === "wav" ? <WavSignalFields session={session} values={draft.values} unit={unit} channels={preview?.wav_channels}
      setBusy={setFileBusy} setError={setFileError} onChange={(values) =>
        setDrafts((previous) => ({ ...previous, wav: { kind: "wav", values } }))} />
      : kind === "piecewiseLinear" ? <div className="pwl-fields">
      <div className="pwl-file-actions" role="group" aria-label="PWL file">
        <button type="button" disabled={confirmNew} onClick={requestNew}>New</button>
        <button type="button" disabled={confirmNew} onClick={() => { void loadPwl(); }}>Open…</button>
        <button type="button" disabled={confirmNew || (!!pwlFile.name && !pwlChanged)} onClick={() => { void savePwl(false); }}>Save</button>
        <button type="button" disabled={confirmNew} onClick={() => { void savePwl(true); }}>Save As…</button>
        <button type="button" disabled={confirmNew} onClick={() => { void setFont(); }}>Set Font…</button>
        <button type="button" disabled={confirmNew} onClick={() => { void openOptions(); }}>Options…</button>
        <span>{pwlFile.name}</span>
      </div>
      {confirmNew && <div className="pwl-file-actions" role="group" aria-label="Unsaved PWL text">
        <span>Save the current PWL text?</span>
        <button type="button" onClick={() => { void savePwl(false, true); }}>Save and start new</button>
        <button type="button" onClick={newPwl}>Discard text</button>
        <button type="button" onClick={() => setConfirmNew(false)}>Keep editing</button>
      </div>}
      <label>PWL text
        <textarea ref={source} value={pwl.values[0]} rows={8} wrap="off" spellCheck={false} disabled={confirmNew}
          style={{ ...fontStyle(sourceFont), fontFamily: `${sourceFont.family}, monospace`, color: sourceFont.color ?? undefined }}
          onContextMenu={(event) =>
          {
            event.preventDefault();
            const rect = event.currentTarget.getBoundingClientRect();
            setMenu({ source: event.currentTarget, x: event.clientX || rect.left + 12, y: event.clientY || rect.top + 12 });
          }}
          onChange={(event) => setPwl(event.target.value, pwl.values[1])} />
      </label>
      {menu && <ObjectMenu position={menu} label="PWL text" onClose={() => setMenu(undefined)}
        actions={[
          { label: "Set Font…", run: () => { void setFont(); } },
          { label: "Options…", run: () => { void openOptions(); } }
        ]} />}
      <label className="pwl-repeat">
        <input type="checkbox" checked={Number(pwl.values[1]) > 0} disabled={confirmNew}
          onChange={(event) => setPwl(pwl.values[0], event.target.checked ? "1" : "0")} />
        Repeat entire table
      </label>
    </div> : <div className="signal-fields">
      {signalShapes[kind].fields.map(([name, fieldUnit], index) =>
        <label key={name}>{name} [{fieldUnit === "level" ? unit : fieldUnit}]
          <input value={draft.values[index] ?? ""} onChange={(event) =>
          {
            const text = event.target.value;
            setDrafts({ ...drafts, [kind]: { kind, values: draft.values.map((value, at) => at === index ? text : value) } });
          }} />
        </label>)}
    </div>}
  </Dialog>
  {editingProgram && <InterpreterSignalDialog session={session} program={program} setProgram={setProgram}
    existingPwl={(kind === "piecewiseLinear" || !!drafts.piecewiseLinear) && !!pwl.values[0].trim()} onCancel={() => setEditingProgram(false)}
    renderPreview={points => <PreviewPlot preview={{ unit, points }} />}
    onUseProgram={() =>
    {
      setProgramDraft([program.source, program.end, program.subdivisions]);
      setKind("program");
      setEditingProgram(false);
    }}
    onAccept={text =>
    {
      // Start a fresh PWL draft so Save cannot overwrite a previously opened file.
      setPwlFile({ name: "", text: "", repeat: "0" });
      setPwl(text, "0");
      setKind("piecewiseLinear");
      setEditingProgram(false);
    }} />}
  {options && <PwlOptionsDialog initial={options} repeat={pwl.values[1]} onCancel={() => setOptions(undefined)}
    onAccept={(text, repeat) =>
    {
      // FUN_01126a70 re-evaluates the source only after OK, even for an
      // unchanged table whose linked FILE may have changed on disk.
      setPwl(text, repeat);
      restoreSourceFocus.current = true;
      setOptions(undefined);
    }} />}
  {fontError && <SignalFontDialog initial={sourceFont} reason={fontError} onClose={(font) =>
  {
    if (font) { setSourceFont(font); }
    setFontError("");
  }} />}</>;
}

function ProgramFields({ values, onChange }: { values: string[]; onChange: (values: string[]) => void })
{
  const [source, duration, subdivisions] = values;
  return <div className="pwl-fields">
    <label>Signal(t) source
      <textarea rows={5} wrap="off" spellCheck={false} value={source}
        onChange={event => onChange([event.target.value, duration, subdivisions])} />
    </label>
    <div className="signal-fields">
      <label>Preview duration [s]<input type="number" step="any" min="0" value={duration}
        onChange={event => onChange([source, event.target.value, subdivisions])} /></label>
      <label>Subdivisions<input type="number" min="1" value={subdivisions}
        onChange={event => onChange([source, duration, event.target.value])} /></label>
    </div>
  </div>;
}

function NoiseFields({ signal, unit, onChange }: { signal: GeneratorSignal; unit: "V" | "A"; onChange: (signal: GeneratorSignal) => void })
{
  const [mode, smoothing, rms, bandwidth] = signal.values;
  const update = (index: number, text: string) =>
    onChange({ ...signal, values: signal.values.map((value, at) => at === index ? text : value) });
  return <div className="noise-fields">
    <div className="signal-fields">
      <label>Mode
        <select value={mode} onChange={(event) => update(0, event.target.value)}>
          {mode !== "0" && <option value={mode} disabled>{`Unknown mode (${mode})`}</option>}
          <option value="0">White noise</option>
        </select>
      </label>
      <label>RMS [{unit}]<input value={rms} onChange={(event) => update(2, event.target.value)} /></label>
      <label>Bandwidth [Hz]<input value={bandwidth} onChange={(event) => update(3, event.target.value)} /></label>
    </div>
    <label className="pwl-repeat">
      <input type="checkbox" checked={smoothing === "1"} onChange={(event) => update(1, event.target.checked ? "1" : "0")} />
      Smoothing filter
    </label>
  </div>;
}

function PreviewPlot({ preview: { unit, points } }: { preview: GeneratorPreview })
{
  const start = points[0][0]; const end = points[points.length - 1][0];
  const levels = points.map((point) => point[1]);
  const min = Math.min(...levels); const max = Math.max(...levels);
  const scale = Math.max(Math.abs(min), Math.abs(max)) || 1;
  const delta = max / scale - min / scale;
  const left = 78; const top = 18; const width = 446; const height = 140;
  const x = (time: number) => left + (time - start) / (end - start) * width;
  const y = (level: number) => top + (delta === 0 ? 0.5 : 0.95 - 0.9 * (level / scale - min / scale) / delta) * height;
  const number = (value: number) => Number(value.toPrecision(4)).toString();
  return <svg role="img" aria-label={`Waveform preview in ${unit}`} viewBox="0 0 546 196">
    <title>{`Excitation from ${number(start)} to ${number(end)} seconds`}</title>
    <rect x={left} y={top} width={width} height={height} className="signal-grid" />
    {min < 0 && max > 0 && <path d={`M${left} ${y(0)}h${width}`} className="signal-grid" />}
    <polyline className="signal-curve" points={points.map(([time, value]) => `${x(time)},${y(value)}`).join(" ")} />
    <text x={left - 8} y={y(max)} textAnchor="end" dominantBaseline="middle">{number(max)} {unit}</text>
    {min !== max && <text x={left - 8} y={y(min)} textAnchor="end" dominantBaseline="middle">{number(min)} {unit}</text>}
    <text x={left} y={top + height + 20}>{number(start)} s</text>
    <text x={left + width} y={top + height + 20} textAnchor="end">{number(end)} s</text>
  </svg>;
}
