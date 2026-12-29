import { useState } from "react";
import { Schematic } from "../Schematic";
import { Icon } from "../Icon";
import { Dialog } from "../shared/Dialog";
import { pinPoint } from "../virtual-connections/terminals";
import type { Edit, Part, Point, Snapshot } from "../types";
import type { Send } from "./Lessons";

interface Props { sheet: Snapshot; send: Send }
type Meter = "Ammeter" | "Voltmeter";
type Tool = "pan" | "wire" | "remove" | Meter;
const instructions = {
  pan: "Drag to pan. Scroll to zoom. Changes stay in your attempt.",
  wire: "Click two grid points or pins. Press Esc to cancel.",
  Voltmeter: "Place on the grid, then wire in parallel.",
  Ammeter: "Open a wire first. Place the ammeter and wire it in series.",
  remove: "Click a wire segment or meter to remove it.",
};
const removable = (part: Part) => !part.hidden && !part.locked && (part.kind === "Voltmeter" || part.kind === "Ammeter");

export function LessonCircuit({ sheet, editing, send }: Props & { editing: boolean })
{
  const [tool, choose] = useState<Tool>("pan");
  const [dialog, open] = useState<"restore" | "target">();
  const [miss, setMiss] = useState(false);

  function select(next: Tool)
  {
    choose(next);
    setMiss(false);
  }

  // Keep the full editor command surface out of the student session.
  async function edit(action: Edit)
  {
    if (!editing) { return; }
    if (action.type === "wire" && tool === "wire")
    { send({ type: "addWire", from: action.from, to: action.to }); }
    else if (action.type === "place" && (tool === "Voltmeter" || tool === "Ammeter") && action.kind === tool)
    { send({ type: "addMeter", kind: tool, at: action.at }, () => select("wire")); }
  }

  function remove(id?: number)
  {
    if (!editing || tool !== "remove") { return; }
    if (id == null || !(sheet.wires.some(w => w.id === id && w.kind === "Wire") ||
      sheet.parts.some(p => p.id === id && removable(p))))
    {
      setMiss(true);
      return;
    }
    setMiss(false);
    send({ type: "remove", id });
  }

  return <>
    {editing && <section className="lesson-tools" aria-label="Circuit tools">
      <div className="lesson-row">
        {(["pan", "wire", "Voltmeter", "Ammeter", "remove"] as const).map(item =>
          <button key={item} aria-pressed={tool === item} onClick={() => select(item)}>
            {(item === "pan" || item === "wire") && <Icon name={item} />}
            {item[0].toUpperCase() + item.slice(1)}
          </button>)}
        <span className="toolbar-spacer" />
        <button onClick={() => open("restore")}><Icon name="undo" />Restore…</button>
      </div>
      <div className="lesson-row">
        <small aria-live="polite" className={miss ? "lesson-cost" : undefined}>
          {miss ? "Choose an unlocked meter or a wire." : instructions[tool]}
        </small>
        {tool !== "pan" && <button className="lesson-target" onClick={() => open("target")}>
          {tool === "wire" ? "Connect pins…" : tool === "remove" ? "Choose item…" : "Coordinates…"}
        </button>}
      </div>
    </section>}
    <div className="lesson-sheet">
      <Schematic fitOnResize document={sheet} tool={tool === "remove" ? "voltageProbe" : tool} enabled={editing}
        onEdit={edit} onProbe={(_, wire, part) => remove(wire ?? part)}
        onCursor={() => {}} onEscape={() => select("pan")} />
    </div>
    {editing && dialog === "target" && tool !== "pan" && <Target sheet={sheet} tool={tool}
      edit={action => { select("pan"); edit(action); open(undefined); }}
      remove={id => { remove(id); open(undefined); }} cancel={() => open(undefined)} />}
    {editing && dialog === "restore" && <Dialog title="Restore original wiring and meters?" busy={false}
      showHelp={false} helpAvailable={false} error="" initialFocus="footer button" submitLabel="Restore"
      onCancel={() => open(undefined)} onSubmit={() =>
      {
        open(undefined);
        select("pan");
        send({ type: "restoreWiring" });
      }}>
      <p>Changes to wires and meters will be lost. Component replacements and answers are kept.</p>
    </Dialog>}
  </>;
}

function Target({ sheet, tool, edit, remove, cancel }: {
  sheet: Snapshot; tool: Exclude<Tool, "pan">; edit: (action: Edit) => void; remove: (id: number) => void; cancel: () => void;
})
{
  const [first, setFirst] = useState("");
  const [second, setSecond] = useState("");
  const common = { busy: false, error: "", showHelp: false, helpAvailable: false, onCancel: cancel };
  const coordinates = (p: Point) => `(${p.x}, ${p.y})`;
  if (tool === "remove")
  {
    return <Dialog {...common} title="Remove a wire or meter" initialFocus="select" submitLabel="Remove"
      submitDisabled={!first} onSubmit={() => remove(Number(first))}>
      <label>Wire or meter<select value={first} onChange={event => setFirst(event.target.value)} required>
        <option value="">Select</option>
        {sheet.parts.filter(removable).map(p => <option key={p.id} value={p.id}>{p.kind} {p.label} {coordinates(p.at)}</option>)}
        {sheet.wires.filter(w => w.kind === "Wire").map(w => <option key={w.id} value={w.id}>
          Wire {w.id} · {coordinates(w.from)} to {coordinates(w.to)}
        </option>)}
      </select></label>
    </Dialog>;
  }
  if (tool === "wire")
  {
    const pins = sheet.parts.filter(p => !p.hidden).flatMap(p => p.pins.map((pin, index) =>
      ({ label: `${p.label || p.kind} · ${pin.name || index + 1}`, at: pinPoint(p, index) })));
    const options = pins.map(({ label, at }, index) => <option key={index} value={index}>{label} {coordinates(at)}</option>);
    const from = pins[Number(first)]?.at;
    const to = pins[Number(second)]?.at;
    return <Dialog {...common} title="Connect pins" initialFocus="select" submitLabel="Add wire"
      submitDisabled={!first || !second || (from?.x === to?.x && from?.y === to?.y)}
      onSubmit={() => edit({ type: "wire", from, to })}>
      <label>From pin<select value={first} onChange={event => setFirst(event.target.value)} required>
        <option value="">Select</option>{options}
      </select></label>
      <label>To pin<select value={second} onChange={event => setSecond(event.target.value)} required>
        <option value="">Select</option>{options}
      </select></label>
    </Dialog>;
  }
  return <Dialog {...common} title={`Place ${tool.toLowerCase()}`} initialFocus="input" submitLabel="Place"
    onSubmit={() => edit({ type: "place", kind: tool, at: { x: Number(first), y: Number(second) } })}>
    <label>Grid X<input type="number" value={first} onChange={event => setFirst(event.target.value)} required /></label>
    <label>Grid Y<input type="number" value={second} onChange={event => setSecond(event.target.value)} required /></label>
  </Dialog>;
}

export function Replacement({ sheet, send, candidates, replacements }: Props & { candidates: number[]; replacements: number[] })
{
  const [selected, setSelected] = useState("");
  const labels = new Map(sheet.parts.map(part => [part.id, part.label]));
  const label = (id: number) => labels.get(id) || `Part ${id}`;
  const remaining = candidates.filter(id => !replacements.includes(id));
  return <section className="lesson-advisor" aria-label="Replacement">
    <label>Component to replace<select value={selected} onChange={event => setSelected(event.target.value)} disabled={!remaining.length}>
      <option value="">Select</option>
      {remaining.map(id => <option key={id} value={id}>{label(id)}</option>)}
    </select></label>
    <small>Restores the nominal value for this attempt. Each replacement is recorded and cannot be undone.</small>
    <button disabled={!selected} onClick={() => send({ type: "replace", id: Number(selected) }, () => setSelected(""))}>
      Replace with nominal
    </button>
    {!!replacements.length && <small aria-live="polite">Replaced {replacements.map(label).join(", ")}</small>}
  </section>;
}
