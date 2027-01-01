import { Rsx } from "../instruments/Rsx";
import { useState } from "react";
import { Schematic } from "../Schematic";
import { Icon } from "../Icon";
import { Dialog } from "../shared/Dialog";
import { pinPoint } from "../virtual-connections/terminals";
import type { Edit, Part, Snapshot } from "../types";
import type { Send } from "./Lessons";

interface Props { sheet: Snapshot; send: Send }
type Meter = "Ammeter" | "Voltmeter";
type Tool = "pan" | "wire" | "remove" | Meter;
type CircuitCommand = { type: "Select"; tool: Tool } | { type: "Restore" | "Target" };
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
    <Rsx<CircuitCommand> view="LessonCircuit" snapshot={{ editing, tool, miss }} send={command => {
      if (command.type === "Select") { select(command.tool); }
      else { open(command.type === "Restore" ? "restore" : "target"); }
    }} slots={{
      pan: <Icon name="pan" />, wire: <Icon name="wire" />, undo: <Icon name="undo" />,
      sheet: <Schematic fitOnResize document={sheet} tool={tool === "remove" ? "voltageProbe" : tool} enabled={editing}
        onEdit={edit} onProbe={(_, wire, part) => remove(wire ?? part)}
        onCursor={() => {}} onEscape={() => select("pan")} />,
    }} />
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
  type TargetEvent = Extract<Edit, { type: "wire" | "place" }> | { type: "remove"; id: number };
  const [action, update] = useState<TargetEvent | null>(null);
  const parts = sheet.parts.filter(part => tool === "remove" ? removable(part) : !part.hidden)
    .map(part => ({ id: part.id, kind: part.kind, label: part.label, at: part.at,
      pins: part.pins.map((pin, index) => ({ name: pin.name, at: pinPoint(part, index) })) }));
  const wires = sheet.wires.filter(wire => wire.kind === "Wire");
  return <Dialog busy={false} error="" showHelp={false} helpAvailable={false} onCancel={cancel}
    title={tool === "remove" ? "Remove a wire or meter" : tool === "wire" ? "Connect pins" : "Place " + tool.toLowerCase()}
    initialFocus="select, input" submitLabel={tool === "remove" ? "Remove" : tool === "wire" ? "Add wire" : "Place"}
    submitDisabled={!action} onSubmit={() => {
      if (action?.type === "remove") { remove(action.id); }
      else if (action) { edit(action); }
    }}>
    <Rsx<{ action: TargetEvent | null }> view="LessonTarget" snapshot={{ tool, parts, wires }}
      send={response => update(response.action)} />
  </Dialog>;
}

export function Replacement({ sheet, send, candidates, replacements }: Props & { candidates: number[]; replacements: number[] })
{
  const labels = Object.fromEntries(sheet.parts.map(part => [part.id, part.label]));
  return <Rsx<{ id: number }> view="LessonReplacement" snapshot={{ candidates, replacements, labels }}
    send={({ id }) => send({ type: "replace", id })} />;
}
