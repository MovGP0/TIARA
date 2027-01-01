import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { interpreterSymbols, testInterpreterSignal } from "../bridge";
import type { InterpreterSymbol } from "../bridge";
import { InterpreterSymbols, symbolText } from "../interpreter/InterpreterSymbols";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";

export const initialSignalProgram = {
  source: "Function Signal(t);\nBegin\n  Signal := sin(2*pi*1000*t);\nEnd;",
  start: "0", end: "0.001", subdivisions: "100",
};
type Program = typeof initialSignalProgram;
type Samples = [number, number][];
type SignalCommand = { Error: string } | { Confirm: string } | { Accept: string }
  | { Test: { start: number; end: number; subdivisions: number } };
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
  const host = useRef<HTMLDivElement>(null);
  const [symbols, setSymbols] = useState<InterpreterSymbol[]>();
  const [symbolError, setSymbolError] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [samples, setSamples] = useState<Samples>();
  const [confirm, setConfirm] = useState<string>();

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
    const pane = host.current?.querySelector("textarea");
    if (!pane) { return; }
    pane.setRangeText(symbolText(symbol), pane.selectionStart, pane.selectionEnd, "end");
    edit({ source: pane.value });
    pane.focus();
  }
  async function send(command: SignalCommand) {
    if ("Error" in command) { setError(command.Error); return; }
    if ("Confirm" in command) { setConfirm(command.Confirm); return; }
    if ("Accept" in command) { onAccept(command.Accept); return; }
    const { start, end, subdivisions } = command.Test;
    setBusy(true);
    setError("");
    setSamples(undefined);
    try { setSamples(await testInterpreterSignal(session, program.source, start, end, subdivisions)); }
    catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }

  return <><Dialog title="User defined signal" className="interpreter-signal" initialFocus="textarea"
    busy={busy} error={error} showHelp={false} helpAvailable={false}
    actions={<Rsx view="InterpreterSignalActions" snapshot={{ busy, program, existingPwl, samples }} send={send} />}
    submitLabel="Use program" submitDisabled={!samples || Number(program.start) !== 0} onCancel={onCancel} onSubmit={onUseProgram}>
    <div ref={host} style={{ display: "contents" }}>
      <Rsx view="InterpreterSignalDialog"
        snapshot={{ program, busy, sampleCount: samples?.length, symbolsLoaded: !!symbols, symbolError }}
        send={edit} slots={{
          preview: samples && renderPreview(samples),
          symbols: symbols && <InterpreterSymbols symbols={symbols} onInsert={insert} />,
        }} />
    </div>
  </Dialog>
  {confirm !== undefined && <Dialog title="Replace PWL draft?" busy={false} error="" showHelp={false} helpAvailable={false}
    initialFocus="footer button[type=button]" onCancel={() => setConfirm(undefined)} onSubmit={() => onAccept(confirm)} submitLabel="Replace">
    <p>Replace the current PWL text with these samples and turn off repeat?</p>
  </Dialog>}</>;
}
