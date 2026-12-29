import { useState } from "react";
import { Dialog } from "../shared/Dialog";
import { format, layers } from "./rules";
import type { Rules, Track } from "./types";
import "./net-editor.css";

interface Props
{
  rules: Rules;
  nets: string[];
  tracks: Track[];
  busy: boolean;
  error: string;
  cancel: () => void;
  apply: (rules: Rules, resize: boolean) => void;
}

type Unit = "mm" | "mil";
// Keep the value in its original unit so switching units cannot round a saved width.
type Length = number | { text: string; unit: Unit };
type NetClass = { id: number; name: string; width: Length };
type Assignment = { id?: number; width?: Length };
const factor = { mm: 1, mil: 0.0254 };
const pageSize = 32;

function mm(value: Length)
{
  return typeof value === "number" ? value : Number(value.text) * factor[value.unit];
}
function valid(value: Length)
{
  return mm(value) >= 0.001 && mm(value) <= 100;
}
function display(value: Length, unit: Unit)
{
  if (typeof value !== "number" && value.unit === unit) { return value.text; }
  return format(mm(value) / factor[unit]);
}
function Measure({ label, unit, value, change, optional = false }: {
  label: string; unit: Unit; value?: Length; change: (length: Length) => void; optional?: boolean;
})
{
  return <input type="number" step="any" aria-label={label} required={!optional} placeholder={optional ? "Inherit" : undefined}
    aria-invalid={value === undefined ? !optional : !valid(value)}
    value={value === undefined ? "" : display(value, unit)}
    onChange={event => change({ text: event.target.value, unit })} />;
}

function classIssue(classes: NetClass[])
{
  const names = new Set<string>();
  for (const entry of classes)
  {
    const name = entry.name.trim().toLowerCase();
    if (!name || new TextEncoder().encode(entry.name.trim()).length > 64)
    {
      return "Enter a class name of up to 64 bytes.";
    }
    if (names.has(name)) { return "Class names must be unique."; }
    names.add(name);
  }
  return "";
}

export function NetEditor({ rules, nets, tracks, busy, error, cancel, apply }: Props)
{
  const [unit, setUnit] = useState<Unit>("mm");
  const [count, setCount] = useState(rules.layers);
  const [grid, setGrid] = useState<Length>(rules.grid);
  const [clearance, setClearance] = useState<Length>(rules.clearance);
  const [width, setWidth] = useState<Length>(rules.width);
  const [resize, setResize] = useState(false);
  const [classes, setClasses] = useState<NetClass[]>(() => rules.classes.map((item, id) => ({ ...item, id })));
  const [assignments, setAssignments] = useState(() => new Map<string, Assignment>(rules.nets.map(item =>
    [item.net, { id: classes.find(c => c.name === item.class)?.id, width: item.width ?? undefined }])));
  const [selection, setSelection] = useState(new Set<string>());
  const [search, setSearch] = useState("");
  const [page, setPage] = useState(0);
  const [submitted, setSubmitted] = useState(false);

  const lookup = new Map(classes.map(c => [c.id, c]));
  const filtered = nets.filter(net => net.toLowerCase().includes(search.toLowerCase()));
  const visible = filtered.slice(page * pageSize, (page + 1) * pageSize);
  const issue = classIssue(classes) ||
    (count === 1 && tracks.some(track => track.layer === "back") ? "Remove back tracks before switching to front copper only." : "") ||
    (![width, grid, clearance, ...classes.map(c => c.width)].every(valid) ||
      [...assignments.values()].some(item => item.width !== undefined && !valid(item.width))
      ? "Widths, grid and clearance must be between 0.001 and 100 mm." : "");

  function save()
  {
    if (issue) { return; }
    setSubmitted(true);
    apply({
      layers: count, grid: mm(grid), width: mm(width), clearance: mm(clearance),
      classes: classes.map(c => ({ name: c.name.trim(), width: mm(c.width) })),
      nets: [...assignments].map(([net, item]) => ({
        net, class: item.id === undefined ? null : lookup.get(item.id)!.name.trim(),
        width: item.width === undefined ? null : mm(item.width),
      })),
    }, resize);
  }

  function assign(net: string, patch: Assignment)
  {
    const updated = new Map(assignments);
    for (const key of selection.has(net) ? selection : [net])
    {
      const item = { ...updated.get(key), ...patch };
      if (item.id === undefined && item.width === undefined) { updated.delete(key); }
      else { updated.set(key, item); }
    }
    setAssignments(updated);
  }

  function remove(id: number)
  {
    setClasses(classes.filter(c => c.id !== id));
    const updated = new Map(assignments);
    for (const [net, item] of updated)
    {
      if (item.id !== id) { continue; }
      if (item.width === undefined) { updated.delete(net); }
      else { updated.set(net, { width: item.width }); }
    }
    setAssignments(updated);
  }

  function add()
  {
    const id = (classes.at(-1)?.id ?? -1) + 1;
    let suffix = classes.length + 1;
    while (classes.some(c => c.name.trim().toLowerCase() === "class " + suffix)) { suffix++; }
    setClasses([...classes, { id, name: "Class " + suffix, width }]);
  }

  const length = (label: string, value: Length, change: (length: Length) => void) =>
    <label>{label}<Measure {...{ label, unit, value, change }} /></label>;

  return <Dialog title="Net Editor" className="pcb-net-editor" busy={busy} error={issue || (submitted ? error : "")}
    onCancel={cancel} onSubmit={save} submitDisabled={!!issue} submitLabel="Apply" showHelp={false} helpAvailable={false}
    initialFocus='[aria-label="Track width"]' onKeyDown={event =>
    {
      if (event.key === "Escape")
      {
        event.preventDefault();
        if (!event.repeat && !busy) { cancel(); }
      }
      if (event.key === "F4" || (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p") { event.preventDefault(); }
    }}>
    <div className="net-heading">
      <h3>Board defaults</h3>
      <label>Units <select value={unit} onChange={event => setUnit(event.target.value as Unit)}>
        <option value="mm">mm</option><option value="mil">mil</option>
      </select></label>
    </div>
    <div className="net-defaults">
      <label>Copper layers<select value={count} onChange={event => setCount(Number(event.target.value))}>
        {layers.map(layer => <option key={layer.count} value={layer.count}>{layer.label}</option>)}
      </select></label>
      {length("Grid", grid, setGrid)}
      {length("Clearance", clearance, setClearance)}
      {length("Track width", width, setWidth)}
      <button type="button" disabled={!assignments.size || !valid(width)} onClick={() => setAssignments(new Map())}
        title="Reset every net to the default track width, clearing class assignments and width overrides">Modify all</button>
    </div>
    <small>Modify all resets every net to the default track width. Class definitions are kept.</small>
    <div className="net-heading">
      <h3>Net classes <span>{classes.length}</span></h3>
      <button type="button" disabled={classes.length >= 128 || !valid(width)} onClick={add}>Add class</button>
    </div>
    {classes.length ? <div className="net-classes">
      {classes.map((c, i) => <div key={c.id}>
        <input aria-label={"Class name " + (i + 1)} value={c.name} autoFocus={c.id >= rules.classes.length}
          onFocus={event => event.target.select()} onChange={event => setClasses(classes.map(item =>
            item.id === c.id ? { ...c, name: event.target.value } : item))} />
        {length("Width", c.width, width => setClasses(classes.map(item => item.id === c.id ? { ...c, width } : item)))}
        <button type="button" aria-label={"Delete class " + c.name} title="Return assigned nets to the default class. Keep width overrides."
          onClick={() => remove(c.id)}>Delete</button>
      </div>)}
    </div> : <small>Add a class to share a track width across several nets.</small>}
    <div className="net-heading">
      <h3>Nets <span>{nets.length}</span></h3>
      {selection.size > 0 && <button type="button" onClick={() => setSelection(new Set())}>Clear selection ({selection.size})</button>}
      <input type="search" aria-label="Filter nets" placeholder="Filter nets" value={search}
        onKeyDown={event => { if (event.key === "Enter") { event.preventDefault(); } }}
        onChange={event => { setSearch(event.target.value); setPage(0); }} />
    </div>
    <small>Check nets to edit them together. A width override takes priority over the class.</small>
    <div className="net-table">
      <table>
        <thead><tr><th>Net</th><th>Class</th><th>Override ({unit})</th><th>Width ({unit})</th></tr></thead>
        <tbody>
          {visible.map(net =>
          {
            const item = assignments.get(net);
            const inherited = item?.id === undefined ? width : lookup.get(item.id)!.width;
            const effective = item?.width ?? inherited;
            return <tr key={net} data-selected={selection.has(net)}>
              <th scope="row"><label><input type="checkbox" checked={selection.has(net)} onChange={event =>
              {
                const updated = new Set(selection);
                if (event.target.checked) { updated.add(net); } else { updated.delete(net); }
                setSelection(updated);
              }} />{net}</label></th>
              <td><select aria-label={"Class for " + net} value={item?.id ?? ""}
                onChange={event => assign(net, { id: event.target.value === "" ? undefined : Number(event.target.value) })}>
                <option value="">Board default</option>
                {classes.map(c => <option key={c.id} value={c.id}>{c.name}</option>)}
              </select></td>
              <td><Measure label={"Override for " + net} unit={unit} value={item?.width} optional
                change={value => assign(net, { width: typeof value === "object" && !value.text ? undefined : value })} /></td>
              <td>{valid(effective) ? format(mm(effective) / factor[unit]) : "—"}</td>
            </tr>;
          })}
        </tbody>
      </table>
      {!visible.length && <small>{nets.length ? "No matching nets." : "This board has no named nets."}</small>}
    </div>
    {filtered.length > pageSize && <div className="net-pagination">
      <button type="button" disabled={!page} onClick={() => setPage(page - 1)}>Previous</button>
      {page * pageSize + 1}–{page * pageSize + visible.length} of {filtered.length}
      <button type="button" disabled={(page + 1) * pageSize >= filtered.length} onClick={() => setPage(page + 1)}>Next</button>
    </div>}
    {tracks.length > 0 && <label className="net-resize"><input type="checkbox" checked={resize} onChange={event => setResize(event.target.checked)} />
      Resize existing tracks to match these widths</label>}
  </Dialog>;
}
