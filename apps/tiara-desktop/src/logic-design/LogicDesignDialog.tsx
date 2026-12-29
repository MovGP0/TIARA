import { useEffect, useRef, useState } from "react";
import { analyzeLogicDesign, openWebsite } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { Results, views, type View } from "./Results";
import { names, type LogicAnalysis, type LogicInput } from "./types";
import "./logic-design.css";

interface Draft extends LogicInput { view: View }

export function newFunction(): Draft
{
  return { variables: 3, expression: "", view: "Truth table" };
}

interface Props
{
  draft: Draft;
  onChange: (draft: Draft) => void;
  busy: boolean;
  onCreate: (input: LogicInput) => Promise<void>;
  onClose: () => void;
}

function unavailable(view: View, variables: number)
{
  if (view === "Karnaugh map" && variables > 4) { return "Karnaugh maps support up to four inputs."; }
  if (view === "Schematic" && variables > 5) { return "Schematics support up to five inputs."; }
}

export function LogicDesignDialog({ draft, onChange, busy, onCreate, onClose }: Props)
{
  const { variables, expression, view } = draft;
  const [result, setResult] = useState<LogicAnalysis>();
  const [error, setError] = useState("");
  const [selected, setSelected] = useState<string>();
  const field = useRef<HTMLInputElement>(null);

  function change(input: Draft)
  {
    setError(""); setSelected(undefined);
    if (input.expression !== expression || input.variables !== variables) { setResult(undefined); }
    onChange(unavailable(input.view, input.variables) ? { ...input, view: "Truth table" } : input);
  }

  useEffect(() =>
  {
    if (!expression.trim()) { return; }
    let current = true;
    const timer = window.setTimeout(async () =>
    {
      try
      {
        const analysis = await analyzeLogicDesign({ variables, expression });
        if (current) { setResult(analysis); }
      }
      catch (reason) { if (current) { setError(String(reason)); } }
    }, 180);
    return () => { current = false; window.clearTimeout(timer); };
  }, [variables, expression]);

  async function submit()
  {
    if (!result || variables > 5) { return; }
    if (view !== "Schematic") { onChange({ ...draft, view: "Schematic" }); return; }
    setError("");
    try { await onCreate({ variables, expression }); }
    catch (reason) { setError(String(reason)); }
  }

  return <Dialog title="Logic Design" className="logic-design" initialFocus="input" busy={busy} error={error}
    helpAvailable onHelp={() => void openWebsite("logicDesign").catch(reason => setError(String(reason)))}
    onCancel={onClose} cancelLabel="Close" onSubmit={() => void submit()}
    submitLabel={view === "Schematic" ? "Create new draft" : "Preview schematic"} submitDisabled={!result || variables > 5}
    actions={<button type="button" disabled={busy} onClick={() => { change(newFunction()); field.current?.focus(); }}>New function</button>}>
    <div className="logic-inputs">
      <label>Inputs<select value={variables} onChange={event => change({ ...draft, variables: Number(event.target.value) })}>
        {[2, 3, 4, 5, 6, 7, 8].map(n => <option key={n} value={n}>{n} · A–{names[n - 1]}</option>)}
      </select></label>
      <label>Fout =<input ref={field} value={expression} spellCheck={false} autoComplete="off" placeholder="A'B + AB'"
        onChange={event => change({ ...draft, expression: event.target.value })}
        onKeyDown={event => { if (event.key === "Enter") { event.preventDefault(); } }} /></label>
    </div>
    <p className="logic-syntax">AND <code>AB</code> or <code>A*B</code> · OR <code>A+B</code> · XOR <code>A^B</code> · NOT <code>/A</code>, <code>A'</code> or <code>A"</code> · Group with <code>( )</code> · Constants <code>0 1</code></p>
    <div className="logic-views" role="group" aria-label="View">
      {views.map(item => <button key={item} type="button" aria-pressed={item === view}
        title={unavailable(item, variables)} disabled={!!unavailable(item, variables)}
        onClick={() => onChange({ ...draft, view: item })}>{item}</button>)}
    </div>
    {variables > 4 && <p className="logic-limits">{unavailable("Karnaugh map", variables)} {unavailable("Schematic", variables)}</p>}
    {result ? <Results view={view} result={result} selected={selected} onSelect={setSelected} /> :
      <div className="logic-empty" role="status">{!expression.trim() ? <>
        <p>Enter a Boolean expression using {names.slice(0, variables).split("").join(", ")}.</p>
        <button type="button" onClick={() => change({ ...draft, variables: 3, expression: "AB + AC + BC" })}>Try a three-input majority gate</button>
      </> : error ? "Check the expression and try again." : "Analyzing…"}</div>}
  </Dialog>;
}
