import { useRef, useState } from "react";
import type { AnalysisRun, AnalysisStatus } from "../analysis";
import { processResultCurves } from "../bridge";
import type { CurveDefinition } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { RunResults } from "./RunResults";
import "./post-processor.css";

type Pending = number | CurveDefinition;
type Signal = { name: string; title: string };
const functions = ["+", "-", "*", "/", "^", "sin", "cos", "tan", "log10", "atan", "arc", "radtodeg", "degtorad", "ln", "exp", "abs"];

export function evaluationLimit(run: AnalysisRun)
{
  if (run.archive || run.plots || run.phasorDiagram || run.engine === "Built-in logic solver" || !["time", "sweep"].includes(run.domain ?? ""))
  {
    return "Use a real transient or sweep table. Complex, digital and archived curves cannot be evaluated.";
  }
  return undefined;
}

interface Props
{
  mode: "add" | "evaluate"; run: AnalysisRun; pageName: string; plot: number; labels: Signal[];
  helpAvailable: boolean; onHelp: () => Promise<void>; onCancel: () => void;
  onApply: (status: AnalysisStatus, indexes: number[]) => void;
}

function selected(select: HTMLSelectElement)
{
  return Array.from(select.selectedOptions, option => Number(option.value));
}

function nextName(labels: Signal[], start: number, pending: Pending[] = [])
{
  const taken = new Set([...labels, ...pending.filter(item => typeof item !== "number")].map(item => item.name.toLowerCase()));
  let value = start;
  while (taken.has("myfunction" + value)) { value++; }
  return value;
}

export function PostProcessorDialog({ mode, run, pageName, plot, labels, helpAvailable, onHelp, onCancel, onApply }: Props)
{
  // Keep the command tied to the page and original source names seen at open.
  const [source] = useState(() => ({ id: run.id!, name: pageName, sampleRevision: run.sampleRevision, plot, labels }));
  const [more, setMore] = useState(mode === "evaluate");
  const [filter, setFilter] = useState("");
  const [chosen, setChosen] = useState<number[]>([]);
  const [pending, setPending] = useState<Pending[]>([]);
  const [removed, setRemoved] = useState<number[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [preview, setPreview] = useState<AnalysisRun>();
  const [xy, setXY] = useState(false);
  const [x, setX] = useState("");
  const [y, setY] = useState("");
  const [token, setToken] = useState(0);
  const [counter, setCounter] = useState(() => nextName(labels, 1));
  const [name, setName] = useState("MyFunction" + counter);
  const active = useRef<"x" | "y">("y");
  const xInput = useRef<HTMLInputElement>(null);
  const yInput = useRef<HTMLInputElement>(null);
  const unavailable = evaluationLimit(run);
  const available = source.labels.flatMap(({ name, title }, i) => !pending.includes(i)
    && (name + " " + title).toLowerCase().includes(filter.toLowerCase()) ? [i] : []);
  const stale = source.id !== run.id || source.name !== pageName || source.plot !== plot || source.sampleRevision !== run.sampleRevision;
  const definition: CurveDefinition = { name: name.trim(), expression: y, ...(xy ? { xExpression: x } : {}) };
  function add()
  {
    setPending([...pending, ...available.filter(index => chosen.includes(index))]);
    setChosen([]); setError("");
  }
  function remove()
  {
    setPending(pending.filter((_, i) => !removed.includes(i)));
    setRemoved([]); setError("");
  }
  function insert(value: string)
  {
    const horizontal = xy && active.current === "x";
    const field = horizontal ? xInput.current : yInput.current;
    if (!field) { return; }
    const start = field.selectionStart ?? field.value.length;
    const end = field.selectionEnd ?? start;
    (horizontal ? setX : setY)(field.value.slice(0, start) + value + field.value.slice(end));
    setPreview(undefined); setError("");
    requestAnimationFrame(() => { field.focus(); field.setSelectionRange(start + value.length, start + value.length); });
  }
  function insertToken(index: number)
  {
    setToken(index);
    insert(functions[index] + (index < 5 ? "" : "()"));
  }
  async function process(action: "create" | "preview" | "apply")
  {
    if (busy || stale) { return; }
    const validate = action !== "apply";
    const selected = validate ? [] : pending.filter(item => typeof item === "number");
    const calculated = pending.filter(item => typeof item !== "number");
    const definitions = validate ? [definition] : calculated;
    if (validate && calculated.some(item => item.name.toLowerCase() === definition.name.toLowerCase()))
    {
      setError("A function with that name is already in Curves to insert."); return;
    }
    setPreview(undefined); setError(""); setBusy(true);
    try
    {
      const { id, name, sampleRevision, plot } = source;
      const response = await processResultCurves({ id, name, sampleRevision, plot, selected, definitions, preview: validate });
      if (response.type === "applied") { onApply(response.status, selected); return; }
      if (action === "create")
      {
        const additions = [...pending, definition];
        const next = nextName(source.labels, counter + 1, additions);
        setPending(additions);
        setCounter(next); setName("MyFunction" + next);
      }
      else
      {
        setPreview({ title: "Preview", engine: run.engine, summary: "", domain: "sweep",
          table: { columns: [xy ? x : run.table.columns[0], definition.name], rows: response.points } });
      }
    }
    catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }
  return <Dialog title="Post-processor" className="post-processor" busy={busy} initialFocus={more ? "[data-expression]" : "[data-available]"}
    error={stale ? "The result changed. Close this dialog and select the current page." : error} onCancel={onCancel}
    submitDisabled={!pending.length || stale} onSubmit={() => void process("apply")} helpAvailable={helpAvailable}
    onHelp={() => void onHelp().catch(reason => setError(String(reason)))}
    actions={<button type="button" disabled={busy || !!unavailable} title={unavailable} onClick={() => setMore(!more)}>{more ? "Less <<" : "More >>"}</button>}>
    <label className="dialog-field">Filter<input type="search" value={filter} onChange={event => { setFilter(event.target.value); setChosen([]); }} /></label>
    <div className="processor-lists">
      <label>Available curves<select data-available multiple size={6} value={chosen.map(String)}
        onChange={event => setChosen(selected(event.currentTarget))} onDoubleClick={add}>
        {available.map(i => <option key={i} value={i} title={source.labels[i].name}>{source.labels[i].title}</option>)}
      </select></label>
      <div>
        <button type="button" disabled={!chosen.length} onClick={add}>{"Add >>"}</button>
        <button type="button" disabled={!removed.length} onClick={remove}>{"<< Remove"}</button>
      </div>
      <label>Curves to insert<select multiple size={6} value={removed.map(String)} onChange={event => setRemoved(selected(event.currentTarget))}>
        {pending.map((item, i) => <option key={i} value={i}>{typeof item === "number" ? source.labels[item].title : item.name}</option>)}
      </select></label>
    </div>
    {unavailable && <p>{unavailable}</p>}
    {more && <section className="processor-edit">
      <div className="processor-actions">
        <button type="button" disabled={chosen.length !== 1} onClick={() => insert(source.labels[chosen[0]].name + (run.domain === "time" ? "(t)" : ""))}>Add curve</button>
        <label>Built-in functions <select value={token} onChange={event => insertToken(Number(event.target.value))}>
          {functions.map((fn, i) => <option key={fn} value={i} disabled={fn === "arc"}>{fn}</option>)}
        </select></label>
        <button type="button" onClick={() => insertToken(token)}>Add function</button>
        <label><input type="checkbox" checked={xy} onChange={event => { setXY(event.target.checked); active.current = event.target.checked ? "x" : "y"; setPreview(undefined); }} /> XY Plot</label>
      </div>
      <div className="processor-expressions">
        {xy && <label>Line Edit - X Part<input ref={xInput} value={x} onFocus={() => { active.current = "x"; }}
          onChange={event => { setX(event.target.value); setPreview(undefined); }} /></label>}
        <label>{xy ? "Line Edit - Y Part" : "Line Edit"}<input ref={yInput} data-expression value={y} onFocus={() => { active.current = "y"; }}
          onChange={event => { setY(event.target.value); setPreview(undefined); }} /></label>
      </div>
      <div className="processor-actions">
        <label>New function name <input value={name} onChange={event => { setName(event.target.value); setPreview(undefined); }} /></label>
        <button type="button" disabled={stale} onClick={() => void process("create")}>Create</button>
        <button type="button" disabled={stale} onClick={() => void process("preview")}>Preview</button>
      </div>
      <p>{xy ? "An XY plot opens on its own page. Insert it separately." : "Create adds the function to Curves to insert. OK applies the list to this page."}</p>
      {preview && <RunResults run={preview} mode="Curves" />}
    </section>}
  </Dialog>;
}
