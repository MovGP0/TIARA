import { useState } from "react";
import { Rsx } from "../instruments/Rsx";
import type { ConnectionEnd, Edit, Part, Snapshot, VirtualLabel, Wire } from "../types";
import { trapFocus, useModal } from "../shared/modal";
import { editLabel, labelEdit, newLabel, type LabelTarget } from "./netLabels";
import "./virtual-connections.css";

interface Props
{
  sheet: Snapshot;
  item: Part | Wire;
  disabled: boolean;
  onEdit: (edit: Edit) => void;
  onLabel: (target: LabelTarget) => void;
  pin?: number;
  onPinSelect?: (id: number, pin: number) => void;
}

// Omit symbol drawings, embedded models and unrelated sheet data from the view.
function connections(sheet: Snapshot)
{
  const parts = sheet.parts.map(({ id, label, hidden, pins, catalogue }) => {
    const symbol = catalogue?.symbol;
    const library = symbol && typeof symbol === "object" && "Library" in symbol ? symbol.Library : undefined;
    return { id, label, hidden, pins: pins.map(pin => pin.name), numbers: library?.numbers, names: library?.pin_names };
  });
  return { parts, wires: sheet.wires, labels: sheet.virtualLabels, links: sheet.virtualLinks };
}

type ConnectionCommand =
  | { Pin: number }
  | { Add: ConnectionEnd }
  | { Apply: { end: ConnectionEnd; index: number | null; label: string } };

export function ConnectionEditor({ sheet, item, disabled, pin = 1, onPinSelect, onEdit, onLabel }: Props)
{
  const owner = sheet.interactiveOwner;
  if (sheet.format !== "tsm" || !owner || item.kind === "Bus") { return null; }
  function send(command: ConnectionCommand)
  {
    if ("Pin" in command) { onPinSelect?.(item.id, command.Pin); }
    else if ("Add" in command) { onLabel(newLabel(sheet, command.Add)); }
    else if (owner) {
      const { end, index, label } = command.Apply;
      const binding = index === null ? undefined : sheet.virtualLabels?.[index];
      onEdit(labelEdit(owner, binding ? editLabel(binding) : newLabel(sheet, end), label));
    }
  }
  return <div style={{ display: "contents" }} onKeyDown={event => event.stopPropagation()}>
    <Rsx view="ConnectionEditor" snapshot={{ sheet: connections(sheet), owner, id: item.id, pin: "pins" in item ? pin : null, disabled }} send={send} />
  </div>;
}

export function LabelInspector({ sheet, binding, disabled, onLabel, onEdit }: Pick<Props, "sheet" | "disabled" | "onLabel" | "onEdit"> & {
  binding: VirtualLabel;
})
{
  function send(command: "Edit" | "Add" | "Remove")
  {
    if (command === "Edit") { onLabel(editLabel(binding)); }
    else if (command === "Add") { onLabel(newLabel(sheet, binding.end)); }
    else if (sheet.interactiveOwner) { onEdit(labelEdit(sheet.interactiveOwner, editLabel(binding), "")); }
  }
  return <Rsx view="LabelInspector" snapshot={{ sheet: connections(sheet), binding, disabled }} send={send} />;
}

export function NetLabelDialog({ sheet, target, busy, onClose, onApply }: {
  sheet: Snapshot; target: LabelTarget; busy: boolean; onClose: () => void; onApply: (label: string) => Promise<void>;
})
{
  const ref = useModal();
  const [failure, setFailure] = useState({ attempt: 0, message: "" });
  function send(command: "Close" | { Apply: string })
  {
    if (busy) { return; }
    if (command === "Close") { onClose(); }
    else { void onApply(command.Apply).catch(reason => setFailure(old => ({ attempt: old.attempt + 1, message: String(reason) }))); }
  }
  return <dialog ref={ref} className="workbench-dialog net-label-dialog" aria-labelledby="net-label-title"
    aria-busy={busy} aria-modal="true" tabIndex={-1}
    onCancel={event => { event.preventDefault(); send("Close"); }}
    onKeyDown={event => {
      event.stopPropagation();
      trapFocus(event, event.currentTarget);
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s"].includes(event.key.toLowerCase()))) {
        event.preventDefault();
      }
    }}>
    <Rsx key={JSON.stringify([sheet.interactiveOwner, target])} view="NetLabelDialog"
      snapshot={{ sheet: connections(sheet), target, busy, failure }} send={send} />
  </dialog>;
}
