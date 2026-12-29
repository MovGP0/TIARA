import { useRef, useState } from "react";
import type { AnalysisRun, AnalysisStatus } from "../analysis";
import { processResultCurves } from "../bridge";
import type { CurveDefinition } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { RunResults } from "./RunResults";
import { acFunctions, acInputs, acPreview, type Signal } from "./acPostProcessor";
import { filterError, readFilter, windowFilter, type FilterMethod } from "./signalFilter";
import "./post-processor.css";

type Pending = number | CurveDefinition;
const realFunctions = ["+", "-", "*", "/", "^", "sin", "cos", "tan", "log10", "atan", "arc", "radtodeg", "degtorad", "ln", "exp", "abs"];

export function evaluationLimit(run: AnalysisRun)
{
  if (run.postProcessor?.trajectory)
  {
    return run.domain === "frequency" ? "Edit this AC function on its original analysis page." : "Edit this XY plot on its original analysis page.";
  }
  if (run.engine === "Common Simulation Data") { return "Imported CSD data has no circuit project. Run an analysis to create project functions."; }
  if (run.domain === "frequency" && !run.archive && !run.phasorDiagram)
  {
    return run.postProcessor?.acSignals?.length ? undefined : "Run an AC transfer analysis to evaluate complex signals.";
  }
  if (run.archive || run.plots || run.phasorDiagram || run.engine === "Built-in logic solver" || !["time", "sweep"].includes(run.domain ?? ""))
  {
    return "Use a transient, DC sweep or AC transfer result. Digital and archived curves cannot be evaluated.";
  }
  return undefined;
}

interface Props
{
  mode: "add" | "evaluate"; run: AnalysisRun; pageName: string; plot: number; labels: Signal[];
  helpAvailable: boolean; onHelp: () => Promise<void>; onCancel: () => void;
  onApply: (status: AnalysisStatus, indexes: number[], change: "insert" | "replace" | "show") => void;
}

// Keep trace indexes stable. XY plots and failed expressions still need to
// be reachable even though they have no column on the source diagram.
function availableSignals(run: AnalysisRun, labels: Signal[]): Signal[]
{
  const project = run.postProcessor;
  if (project?.acSignals) { return acInputs(labels, project.acSignals, project.definitions); }
  if (!project?.definitions.length || project.trajectory) { return labels; }
  const unmapped = new Map(project.definitions.map(item => [item.name.toLowerCase(), item]));
  const signals = labels.map((signal, index) =>
  {
    if (index + 1 < project.sourceColumns) { return signal; }
    const key = signal.name.toLowerCase();
    const definition = unmapped.get(key);
    if (!definition) { return signal; }
    unmapped.delete(key);
    return { ...signal, definition };
  });
  for (const definition of unmapped.values())
  {
    const name = definition.name;
    signals.push({ name, definition, title: name + (definition.xExpression != null ? " · XY" : " · unavailable") });
  }
  return signals;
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
  const [source] = useState(() => ({ id: run.id!, name: pageName, sampleRevision: run.sampleRevision, plot,
    labels: availableSignals(run, labels), count: labels.length, project: run.postProcessor }));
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
  const [counter, setCounter] = useState(() => nextName(source.labels, 1));
  const [name, setName] = useState("MyFunction" + counter);
  const [editing, setEditing] = useState<string>();
  const [deleting, setDeleting] = useState<string>();
  const active = useRef<"x" | "y">("y");
  const xInput = useRef<HTMLInputElement>(null);
  const yInput = useRef<HTMLInputElement>(null);
  const unavailable = evaluationLimit(run);
  const saved = chosen.length === 1 ? source.labels[chosen[0]].definition : undefined;
  const tracesOnly = chosen.length > 0 && chosen.every(i => i < source.count);
  const changing = !!editing || !!deleting;
  const available = source.labels.flatMap(({ name, title }, i) => !pending.includes(i)
    && (name + " " + title).toLowerCase().includes(filter.toLowerCase()) ? [i] : []);
  const stale = source.id !== run.id || source.name !== pageName || source.plot !== plot || source.sampleRevision !== run.sampleRevision
    || (source.project !== run.postProcessor && JSON.stringify(source.project) !== JSON.stringify(run.postProcessor));
  const definition: CurveDefinition = { name: name.trim(), expression: y, ...(xy ? { xExpression: x } : {}) };
  const transient = run.domain === "time";
  const ac = !!source.project?.acSignals;
  const functions = ac ? acFunctions : realFunctions;
  const signalFilter = ac ? undefined : readFilter(y);
  const issue = ac ? undefined : filterError(signalFilter, transient, y, definition.xExpression);
  const input = chosen.length === 1 ? source.labels[chosen[0]] : undefined;
  const selectedInput = input && (ac ? input.acInput : tracesOnly) ? input.name + (transient ? "(t)" : "") : "";
  const canShow = tracesOnly && !changing && !(ac && pending.some(item => typeof item !== "number"));
  const showing = ac && pending.some(item => typeof item === "number");
  function chooseMethod(method: FilterMethod | "")
  {
    const body = signalFilter?.input ?? y;
    const input = method && !body.trim() ? selectedInput : body;
    let value = input;
    if (method)
    {
      const samples = windowFilter(method);
      const parameter = signalFilter && windowFilter(signalFilter.method) === samples
        ? signalFilter.parameter : samples ? "5" : "1000";
      value = method + "(" + input + "," + parameter + ")";
    }
    setY(value); setError(""); setPreview(undefined);
    // Keep Add curve and Add function inside the wrapper after choosing a method.
    const caret = (method ? method.length + 1 : 0) + input.length;
    requestAnimationFrame(() => yInput.current?.setSelectionRange(caret, caret));
  }
  function add()
  {
    if (!canShow) { return; }
    setPending([...pending, ...available.filter(index => chosen.includes(index))]);
    setChosen([]); setError("");
  }
  function edit(item?: CurveDefinition)
  {
    setEditing(item?.name); setDeleting(undefined); setPreview(undefined); setError("");
    setName(item?.name ?? "MyFunction" + counter); setX(item?.xExpression ?? ""); setY(item?.expression ?? "");
    setXY(!ac && item?.xExpression != null); setMore(true); active.current = "y";
    requestAnimationFrame(() => yInput.current?.focus());
  }
  function remove()
  {
    setPending(pending.filter((_, i) => !removed.includes(i)));
    setRemoved([]); setError("");
  }
  function insert(value: string, call = false)
  {
    const horizontal = xy && active.current === "x";
    const field = horizontal ? xInput.current : yInput.current;
    if (!field) { return; }
    const start = field.selectionStart ?? field.value.length;
    const end = field.selectionEnd ?? start;
    const content = call ? value + "(" + field.value.slice(start, end) + ")" : value;
    (horizontal ? setX : setY)(field.value.slice(0, start) + content + field.value.slice(end));
    setPreview(undefined); setError("");
    const caret = start + content.length - (call && start === end ? 1 : 0);
    requestAnimationFrame(() => { field.focus(); field.setSelectionRange(caret, caret); });
  }
  function insertToken(index: number)
  {
    setToken(index);
    const token = functions[index];
    insert(token, index >= 5 && !["j", "pi", "frequency"].includes(token));
  }
  async function process(action: "create" | "preview" | "apply")
  {
    if (busy || stale || ((action !== "apply" || editing) && issue)) { return; }
    const validate = action !== "apply";
    const selected = validate ? [] : pending.filter(item => typeof item === "number");
    const calculated = pending.filter(item => typeof item !== "number");
    const definitions = validate || editing ? [definition] : calculated;
    if (validate && calculated.some(item => item.name.toLowerCase() === definition.name.toLowerCase()))
    {
      setError("A function with that name is already in Curves to insert."); return;
    }
    setPreview(undefined); setError(""); setBusy(true);
    try
    {
      const { id, name, sampleRevision, plot } = source;
      const response = await processResultCurves({ id, name, sampleRevision, plot, selected, definitions, preview: validate,
        ...(editing ? { edit: editing } : {}), ...(deleting ? { remove: deleting } : {}) });
      if (response.type === "applied")
      {
        onApply(response.status, selected, changing ? "replace" : definitions.length ? "insert" : "show");
        return;
      }
      if (action === "create")
      {
        const additions = [...pending, definition];
        const next = nextName(source.labels, counter + 1, additions);
        setPending(additions);
        setCounter(next); setName("MyFunction" + next);
      }
      else
      {
        setPreview(ac ? acPreview(run, definition.name, response) : { title: "Preview", engine: run.engine, summary: "", domain: "sweep",
          table: { columns: [xy ? x : run.table.columns[0], definition.name], rows: response.points } });
      }
    }
    catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }
  return <Dialog title="Post-processor" className="post-processor" busy={busy} initialFocus={more ? "[data-expression]" : "[data-available]"}
    error={stale ? "The result changed. Close this dialog and select the current page." : error} onCancel={onCancel}
    submitDisabled={(!pending.length && !changing) || stale || !!(editing && issue)} onSubmit={() => void process("apply")} helpAvailable={helpAvailable}
    submitLabel={deleting ? "Delete" : "OK"}
    onHelp={() => void onHelp().catch(reason => setError(String(reason)))}
    actions={!changing && <button type="button" disabled={busy || !!unavailable} title={unavailable} onClick={() => setMore(!more)}>{more ? "Less <<" : "More >>"}</button>}>
    {!!source.project?.errors.length && <ul className="processor-errors" role="alert">
      {source.project.errors.map((message, index) => <li key={index}>{message}</li>)}
    </ul>}
    <label className="dialog-field">Filter<input type="search" value={filter} onChange={event => { setFilter(event.target.value); setChosen([]); }} /></label>
    <div className="processor-lists">
      <label>Available curves<select data-available multiple size={6} value={chosen.map(String)}
        onChange={event => setChosen(selected(event.currentTarget))} onDoubleClick={add}>
        {available.map(i => <option key={i} value={i} title={source.labels[i].name}>{source.labels[i].title}</option>)}
      </select></label>
      <div>
        <button type="button" disabled={!canShow} onClick={add}>{"Add >>"}</button>
        <button type="button" disabled={!removed.length} onClick={remove}>{"<< Remove"}</button>
      </div>
      <label>Curves to insert<select multiple size={6} value={removed.map(String)} onChange={event => setRemoved(selected(event.currentTarget))}>
        {pending.map((item, i) => <option key={i} value={i}>{typeof item === "number" ? source.labels[item].title : item.name}</option>)}
      </select></label>
    </div>
    {unavailable && <p>{unavailable}</p>}
    {!unavailable && source.project && <section className="processor-project" aria-label="Project functions">
      {deleting ? <p>Delete <strong>{deleting}</strong> from this project? This removes the calculated curve.</p>
        : editing ? <div className="processor-actions"><strong>Editing {editing}</strong>
          <button type="button" onClick={() => edit()}>Stop editing</button></div>
        : !!source.project.definitions.length && <div className="processor-actions">
          <button type="button" disabled={!saved || !!pending.length || stale} onClick={() => saved && edit(saved)}>Edit function</button>
          <button type="button" disabled={!saved || !!pending.length || stale} onClick={() =>
          {
            setDeleting(saved?.name); setError(""); setPreview(undefined);
          }}>Delete function</button>
          <span>{pending.length ? "Apply or remove pending curves first." : saved
            ? <code>{saved.xExpression != null ? "(" + saved.xExpression + ", " + saved.expression + ")" : saved.expression}</code>
            : "Select a project function in Available curves."}</span>
        </div>}
      <p>Save the circuit to keep your functions. Running this analysis again recalculates them.</p>
    </section>}
    {more && !deleting && <section className="processor-edit">
      <div className="processor-actions">
        <button type="button" disabled={!selectedInput} onClick={() => insert(selectedInput)}>Add curve</button>
        <label>Built-in functions <select value={token} onChange={event => insertToken(Number(event.target.value))}>
          {functions.map((fn, i) => <option key={fn} value={i} disabled={!ac && fn === "arc"}>{fn}</option>)}
        </select></label>
        <button type="button" onClick={() => insertToken(token)}>Add function</button>
        {!ac && <label><input type="checkbox" checked={xy} onChange={event => { setXY(event.target.checked); active.current = event.target.checked ? "x" : "y"; setPreview(undefined); setError(""); }} /> XY Plot</label>}
      </div>
      {ac && <p className="presentation-hint">Use the original phasors in expressions. <code>mag</code> returns magnitude and <code>phase</code> returns degrees. Use <code>frequency</code> for Hz and <code>j</code> for the imaginary unit.</p>}
      <div className="processor-expressions">
        {xy && <label>Line Edit - X Part<input ref={xInput} value={x} onFocus={() => { active.current = "x"; }}
          onChange={event => { setX(event.target.value); setPreview(undefined); setError(""); }} /></label>}
        <label>{xy ? "Line Edit - Y Part" : "Line Edit"}<input ref={yInput} data-expression value={y} onFocus={() => { active.current = "y"; }}
          onChange={event => { setY(event.target.value); setPreview(undefined); setError(""); }} /></label>
      </div>
      {!xy && !ac && <div className="processor-actions processor-filter">
        <label>Signal filter<select aria-label="Signal filter" value={signalFilter?.method ?? ""} onChange={event => chooseMethod(event.target.value as FilterMethod | "")}>
          <option value="">No filter</option>
          <option value="smooth">Moving average</option><option value="median">Median</option>
          <option value="lowpass" disabled={!transient}>Low-pass RC</option>
          <option value="highpass" disabled={!transient}>High-pass RC</option>
        </select></label>
        {signalFilter && <label>{windowFilter(signalFilter.method) ? "Window (samples)" : "Cutoff (Hz)"}
          <input value={signalFilter.parameter} aria-invalid={!!issue}
            onChange={event =>
            {
              setY(signalFilter.method + "(" + signalFilter.input + "," + event.target.value + ")");
              setError(""); setPreview(undefined);
            }} /></label>}
        {!issue && (signalFilter || !transient) && <p className="presentation-hint">{signalFilter
          ? windowFilter(signalFilter.method) ? "Centered odd window of 3–1001 samples, clipped at both ends."
            : "First-order RC filter. Enter a positive cutoff frequency in Hz."
          : "Low-pass and high-pass filters require a transient analysis."}</p>}
      </div>}
      {issue && <p role="alert" className="dialog-error">{issue}</p>}
      <div className="processor-actions">
        <label>{editing ? "Function name" : "New function name"} <input value={name} onChange={event => { setName(event.target.value); setPreview(undefined); }} /></label>
        {!editing && <button type="button" disabled={stale || !!issue || showing} onClick={() => void process("create")}>Create</button>}
        <button type="button" disabled={stale || !!issue} onClick={() => void process("preview")}>Preview</button>
      </div>
      <p>{editing ? "Preview checks the new expression. OK updates the project function."
        : showing ? "Show the selected curves or remove them before creating an AC function."
        : ac ? "Create queues the function. OK opens each AC function on a separate page."
        : xy ? "An XY plot opens on its own page. Insert it separately." : "Create adds the function to Curves to insert. OK applies the list to this page."}</p>
      {preview && <RunResults run={preview} mode="Curves" />}
    </section>}
  </Dialog>;
}
