import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { interpreterSymbols, testInterpreterSignal } from "../bridge";
import type { InterpreterSymbol } from "../bridge";
import { InterpreterSymbols, symbolText } from "../interpreter/InterpreterSymbols";
import { Dialog } from "../shared/Dialog";

export const initialSignalProgram = {
  source: "Function Signal(t);\nBegin\n  Signal := sin(2*pi*1000*t);\nEnd;",
  start: "0", end: "0.001", subdivisions: "100",
};
type Program = typeof initialSignalProgram;
type Samples = [number, number][];
interface Props
{
  session: string;
  program: Program;
  setProgram: (program: Program) => void;
  existingPwl: boolean;
  onCancel: () => void;
  onAccept: (text: string) => void;
  onUseProgram: () => void;
  renderPreview: (points: Samples) => ReactNode;
}

export function InterpreterSignalDialog({ session, program, setProgram, existingPwl, onCancel, onAccept, onUseProgram, renderPreview }: Props)
{
  const editor = useRef<HTMLTextAreaElement>(null);
  const [symbols, setSymbols] = useState<InterpreterSymbol[]>();
  const [symbolError, setSymbolError] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [samples, setSamples] = useState<Samples>();
  const [confirm, setConfirm] = useState(false);

  useEffect(() =>
  {
    let active = true;
    void interpreterSymbols().then(rows =>
    {
      if (active) { setSymbols(rows); }
    }).catch(reason =>
    {
      if (active) { setSymbolError(String(reason)); }
    });
    return () => { active = false; };
  }, [session]);

  function edit(changes: Partial<Program>)
  {
    setSamples(undefined);
    setError("");
    setProgram({ ...program, ...changes });
  }
  function insert(symbol: InterpreterSymbol)
  {
    const pane = editor.current!;
    pane.setRangeText(symbolText(symbol), pane.selectionStart, pane.selectionEnd, "end");
    edit({ source: pane.value });
    pane.focus();
  }
  async function test()
  {
    const start = Number(program.start);
    const end = Number(program.end);
    const subdivisions = Number(program.subdivisions);
    if (!program.start.trim() || !(start >= 0 && start < end && Number.isFinite(end)))
    {
      setError("Enter a nonnegative start time and a later end time in seconds.");
      return;
    }
    if (!Number.isInteger(subdivisions) || subdivisions < 1 || subdivisions > 1000)
    {
      setError("Enter a whole number of subdivisions from 1 to 1000.");
      return;
    }
    setBusy(true);
    setError("");
    setSamples(undefined);
    try { setSamples(await testInterpreterSignal(session, program.source, start, end, subdivisions)); }
    catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }
  function useSamples()
  {
    if (!samples) { return; }
    if (existingPwl && !confirm) { setConfirm(true); return; }
    onAccept(samples.map(([time, value]) => `${time} ${value}\n`).join(""));
  }

  return <><Dialog title="User defined signal" className="interpreter-signal" initialFocus="textarea"
    busy={busy} error={error} showHelp={false} helpAvailable={false}
    actions={<>
      <button type="button" disabled={busy} onClick={() => void test()}>Test</button>
      <button type="button" disabled={busy || !samples} onClick={useSamples}>Use samples as PWL</button>
    </>}
    submitLabel="Use program" submitDisabled={!samples || Number(program.start) !== 0} onCancel={onCancel} onSubmit={onUseProgram}>
    <div className="signal-program">
      <div>
        <label>Interpreter program
          <textarea ref={editor} spellCheck={false} wrap="off" rows={6} value={program.source}
            onChange={event => edit({ source: event.target.value })} />
        </label>
        <div className="signal-fields">
          <label>Start [s]<input type="number" step="any" min="0" value={program.start}
            onChange={event => edit({ start: event.target.value })} /></label>
          <label>End [s]<input type="number" step="any" min="0" value={program.end}
            onChange={event => edit({ end: event.target.value })} /></label>
          <label>Subdivisions<input type="number" min="1" max="1000" value={program.subdivisions}
            onChange={event => edit({ subdivisions: event.target.value })} /></label>
        </div>
        <p>Preview before DC bias{samples && ` · ${samples.length} samples`}</p>
        <div className="signal-preview" aria-busy={busy}>
          {samples ? renderPreview(samples) : <p>{busy ? "Sampling…" : "Select Test to preview Signal(t)."}</p>}
        </div>
      </div>
      <aside aria-label="Insert a symbol">
        {symbolError ? <p role="alert">{symbolError}</p> : symbols ?
          <InterpreterSymbols symbols={symbols} onInsert={insert} /> : <p>Loading symbols…</p>}
      </aside>
    </div>
    <p>Start at 0 s to save the editable Signal(t) program. Use samples as PWL saves a fixed table for the tested interval.</p>
  </Dialog>
  {confirm && <Dialog title="Replace PWL draft?" busy={false} error="" showHelp={false} helpAvailable={false}
    initialFocus="footer button[type=button]" onCancel={() => setConfirm(false)} onSubmit={useSamples} submitLabel="Replace">
    <p>Replace the current PWL text with these samples and turn off repeat?</p>
  </Dialog>}</>;
}
