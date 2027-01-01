import { useId, useLayoutEffect, useRef, useState } from "react";
import type { AnalysisStatus } from "../analysis";
import * as bridge from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import { SourceEditor } from "../shared/SourceCode";
import "./system-verilog.css";

type Command =
  | { type: "LoadCommand" | "SaveCommand" | "ResetCommand" | "KeepCommand" | "ReplaceCommand" }
  | { type: "TopCommand" | "EndTimeCommand"; value: string }
  | { type: "JumpCommand"; line: number; column: number };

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
  const source = useRef<HTMLTextAreaElement>(null);
  const previous = useRef<HTMLElement | null>(null);
  const label = useId();
  const valid = !!draft.source.trim() && !!draft.endTime.trim() && !replace;

  // Disabling the dialog during a native request also clears browser focus.
  // Restore it so the next run or save shortcut still reaches this dialog.
  useLayoutEffect(() => {
    if (busy || !previous.current) return;
    const target = previous.current.matches(":disabled") ? source.current : previous.current;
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
    const field = source.current;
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

  function send(command: Command) {
    switch (command.type) {
      case "LoadCommand": return void file("load");
      case "SaveCommand": return void file("save");
      case "ResetCommand": return replaceSource(example(initialSource));
      case "KeepCommand": return setReplace(undefined);
      case "ReplaceCommand": if (replace) update(replace); return;
      case "TopCommand": return update({ ...draft, top: command.value });
      case "EndTimeCommand": return update({ ...draft, endTime: command.value });
      case "JumpCommand": return jump(command.line, command.column);
    }
  }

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
    <Rsx view="SystemVerilogDialog"
      snapshot={{ draft, label, replacing: !!replace, notice, report: result?.report, success: !!result?.analysis }}
      send={send}
      slots={{
        source: <SourceEditor ref={source} autoFocus id={label} language="verilog" value={draft.source}
          aria-invalid={!draft.source.trim() || (!!result && !result.analysis)}
          onScroll={event => {
            const field = event.currentTarget;
            const numbers = field.closest(".sv-code")?.querySelector("pre");
            if (numbers) numbers.style.transform = `translateY(-${field.scrollTop}px)`;
          }}
          onChange={event => update({ ...draft, source: event.target.value, dirty: true })} />,
      }}
    />
  </Dialog>;
}
