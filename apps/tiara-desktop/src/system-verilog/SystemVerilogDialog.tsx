import { useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { AnalysisStatus } from "../analysis";
import * as bridge from "../bridge";
import { Dialog } from "../shared/Dialog";
import { SourceEditor } from "../shared/SourceCode";
import "./system-verilog.css";

interface Props {
  initialSource: string;
  owner: string;
  onClose: () => void;
  onResult: (status: AnalysisStatus) => void;
}

interface Draft { source: string; top: string; endTime: string; dirty: boolean }
interface Result { report: string; analysis?: AnalysisStatus }

// Keep the bench as a scratch document for this window. Never reuse results
// after reopening, since the receiving schematic may have changed.
let lastDraft: Draft | undefined;

function example(source: string): Draft {
  return { source, endTime: "80n", top: "", dirty: false };
}

export function SystemVerilogDialog({ initialSource, owner, onClose, onResult }: Props)
{
  const [draft, setDraft] = useState(() => lastDraft ?? example(initialSource));
  const [result, setResult] = useState<Result>();
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");
  const [error, setError] = useState("");
  const [replace, setReplace] = useState<Draft>();
  const source = useRef<HTMLDivElement>(null);
  const numbers = useRef<HTMLPreElement>(null);
  const previous = useRef<HTMLElement | null>(null);
  const label = useId();
  const lines = useMemo(() => {
    const count = draft.source.split(/\r\n?|\n/).length;
    return Array.from({ length: count }, (_, n) => n + 1).join("\n");
  }, [draft.source]);
  const valid = !!draft.source.trim() && !!draft.endTime.trim() && !replace;

  // Disabling the dialog during a native request also clears browser focus.
  // Restore it so the next run or save shortcut still reaches this dialog.
  useLayoutEffect(() => {
    if (busy || !previous.current) return;
    const target = previous.current.matches(":disabled") ? source.current?.querySelector("textarea") : previous.current;
    target?.focus({ preventScroll: true });
    previous.current = null;
  }, [busy]);

  function update(next: Draft)
  {
    lastDraft = next;
    setDraft(next);
    setResult(undefined);
    setReplace(undefined);
    setError("");
    setNotice("");
  }

  function replaceSource(next: Draft)
  {
    if (draft.dirty && draft.source !== next.source) setReplace(next);
    else update(next);
  }

  async function file(action: "load" | "save")
  {
    if (busy) return;
    previous.current = document.activeElement as HTMLElement | null;
    setBusy(true);
    setError("");
    setNotice("");
    try {
      if (action === "load") {
        const text = await bridge.loadSystemVerilog();
        if (text !== null) replaceSource({ ...draft, top: "", source: text, dirty: false });
      } else if (await bridge.saveSystemVerilog(draft.source)) {
        lastDraft = { ...draft, dirty: false };
        setDraft(lastDraft);
        setNotice("Source saved.");
      }
    } catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }

  async function run()
  {
    if (!valid || busy) return;
    previous.current = document.activeElement as HTMLElement | null;
    setResult(undefined);
    setBusy(true);
    setError("");
    setNotice("");
    try {
      setResult(await bridge.runSystemVerilog(owner, draft.source, draft.endTime.trim(), draft.top.trim()));
    } catch (reason) { setResult({ report: String(reason) }); }
    finally { setBusy(false); }
  }

  function jump(line: number, column: number)
  {
    const field = source.current?.querySelector("textarea");
    if (!field) return;
    // Textareas normalize CRLF and count UTF-16 code units. Diagnostics
    // count Unicode scalar values from the beginning of each source line.
    const rows = field.value.split("\n");
    const row = rows[line - 1];
    if (row === undefined) return;
    const chars = Array.from(row);
    const prefix = chars.slice(0, column - 1).join("");
    const start = rows.slice(0, line - 1).reduce((n, text) => n + text.length + 1, prefix.length);
    field.focus();
    field.setSelectionRange(start, start + (chars[column - 1]?.length ?? 0));
    field.scrollTop = (line - 1) * parseFloat(getComputedStyle(field).lineHeight) - field.clientHeight / 2;
    if (field.scrollWidth > field.clientWidth) {
      const measure = document.createElement("span");
      measure.style.cssText = "position:absolute; visibility:hidden; white-space:pre";
      measure.style.font = getComputedStyle(field).font;
      measure.style.tabSize = getComputedStyle(field).tabSize;
      measure.textContent = prefix;
      field.after(measure);
      field.scrollLeft = measure.offsetWidth - field.clientWidth / 2;
      measure.remove();
    }
  }

  const diagnostics = useMemo(() => {
    const locations = new Map<string, [number, number]>();
    for (const match of result?.report.matchAll(/SystemVerilog line (\d+), column (\d+):/gi) ?? []) {
      locations.set(`Line ${match[1]}, column ${match[2]}`, [Number(match[1]), Number(match[2])]);
    }
    return locations;
  }, [result]);
  return <Dialog title="SystemVerilog Test Bench" className="sv-bench" busy={busy} error={error}
    helpAvailable={false} showHelp={false} initialFocus="textarea" submitLabel="Run" cancelLabel="Close"
    submitDisabled={!valid} onSubmit={() => void run()} onCancel={onClose}
    onKeyDown={e => {
      if (e.key === "F5" && !e.repeat) { e.preventDefault(); void run(); }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s" && !replace) {
        e.preventDefault();
        if (!e.repeat) void file("save");
      }
    }}
    actions={<button type="button" disabled={busy || !!replace || !result?.analysis}
      onClick={() => result?.analysis && onResult(result.analysis)}>Show waveforms</button>}>
    <div className="sv-tools">
      <button type="button" disabled={!!replace} onClick={() => void file("load")}>Load .sv…</button>
      <button type="button" disabled={!!replace} title="Save source as .sv (Ctrl+S)" onClick={() => void file("save")}>Save as…</button>
      <button type="button" disabled={!!replace} onClick={() => replaceSource(example(initialSource))}>Reset to example</button>
      <span className="toolbar-spacer" />
      <label>Top module<input value={draft.top} spellCheck={false} placeholder="Automatic"
        onChange={event => update({ ...draft, top: event.target.value })} /></label>
      <label>End time [s]<input value={draft.endTime} spellCheck={false} maxLength={256} aria-invalid={!draft.endTime.trim()}
        onChange={event => update({ ...draft, endTime: event.target.value })} /></label>
    </div>
    {replace && <div role="alert" className="sv-confirm">
      Replace the unsaved source?
      <button type="button" onClick={() => setReplace(undefined)}>Keep editing</button>
      <button type="button" onClick={() => update(replace)}>Replace source</button>
    </div>}
    <div className="sv-workspace">
      <div>
        <div className="sv-heading"><label htmlFor={label}>SystemVerilog source</label>
          <span>{draft.dirty ? "Unsaved edits" : notice}</span></div>
        <div ref={source} className="sv-code" onScrollCapture={event => {
          if (numbers.current && event.target instanceof HTMLTextAreaElement)
            numbers.current.style.transform = `translateY(-${event.target.scrollTop}px)`;
        }}>
          <div className="sv-lines" aria-hidden="true"><pre ref={numbers}>{lines}</pre></div>
          <SourceEditor id={label} language="verilog" value={draft.source} aria-invalid={!draft.source.trim() || (!!result && !result.analysis)}
            onChange={event => update({ ...draft, source: event.target.value, dirty: true })} />
        </div>
      </div>
      <div>
        <div className="sv-heading">Run report</div>
        <section className="sv-report" aria-label="Run report" aria-live="polite">
          {result ? <>
            <pre role={result.analysis ? "status" : "alert"}>{result.report}</pre>
            {Array.from(diagnostics, ([name, [line, column]]) =>
              <button type="button" key={name} onClick={() => jump(line, column)}>Go to {name.toLowerCase()}</button>)}
          </> : <p>{!draft.source.trim() ? "Enter SystemVerilog source." : !draft.endTime.trim() ? "Enter an end time."
            : "Run the bench to see $display output and assertion results."}</p>}
        </section>
      </div>
    </div>
    <p className="sv-hint">Press F5 to run. Close keeps the source in this window. Save as a .sv file to keep it after exit.</p>
  </Dialog>;
}
