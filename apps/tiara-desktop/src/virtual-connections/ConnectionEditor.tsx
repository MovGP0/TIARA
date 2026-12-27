import { useId, useState } from "react";
import type { ConnectionEnd, Edit, Part, Snapshot, VirtualLabel, Wire } from "../types";
import { Dialog } from "../shared/Dialog";
import { editLabel, labelEdit, newLabel, type LabelTarget } from "./netLabels";
import { endpointName, pinPaths, sameEnd } from "./terminals";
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

function suggestions(sheet: Snapshot, end: ConnectionEnd, query: string)
{
  const paths = new Set<string>();
  const filter = query.toLowerCase();
  function add(text: string)
  {
    if (text && text.toLowerCase().includes(filter)) { paths.add(text); }
  }
  for (const binding of sheet.virtualLabels ?? []) { add(binding.label); }
  for (const wire of sheet.wires)
  {
    if (wire.kind !== "Bus" && wire.id !== end.id) { add("W" + wire.id); }
    if (paths.size >= 60) { return [...paths]; }
  }
  for (const part of sheet.parts)
  {
    if (!part.label || part.hidden) { continue; }
    for (let i = 0; i < part.pins.length; i++)
    {
      if (part.id === end.id && i + 1 === end.pin) { continue; }
      const { numbered, named } = pinPaths(part, i);
      add(numbered);
      add(named);
      if (paths.size >= 60) { return [...paths]; }
    }
  }
  return [...paths];
}

function LabelField({ sheet, end, binding, disabled, onEdit }: Pick<Props, "sheet" | "disabled" | "onEdit"> & {
  end: ConnectionEnd; binding?: VirtualLabel;
})
{
  const { label = "", error } = binding ?? {};
  const list = useId();
  const [value, setValue] = useState(label);
  const [focused, setFocused] = useState(false);
  const changed = value.trim() !== label;
  const owner = sheet.interactiveOwner;
  function apply(text: string)
  {
    if (owner && !disabled && text !== label)
    {
      onEdit(labelEdit(owner, binding ? editLabel(binding) : newLabel(sheet, end), text));
    }
  }
  return <form className="connection-field" onSubmit={event => { event.preventDefault(); apply(value.trim()); }}>
    <div>
      <input aria-label="Connection label" value={value} list={list} placeholder="Name or path" disabled={disabled}
        aria-invalid={!!error && !changed} aria-describedby={error && !changed ? list + "-error" : undefined}
        onFocus={() => setFocused(true)} onBlur={() => setFocused(false)}
        onKeyDown={event => { if (event.key === "Escape") { setValue(label); } }}
        onChange={event => setValue(event.target.value)} />
      <datalist id={list}>{focused && suggestions(sheet, end, value).map(path => <option key={path} value={path} />)}</datalist>
      <button type="submit" disabled={!changed || disabled} aria-label="Apply connection label">Apply</button>
    </div>
    {error && !changed && <p id={list + "-error"} role="alert">{error}</p>}
    {label && <button type="button" className="connection-remove" disabled={disabled} onClick={() => apply("")}>Remove label</button>}
  </form>;
}

export function ConnectionEditor({ sheet, item, disabled, pin = 1, onPinSelect, onEdit, onLabel }: Props)
{
  if (sheet.format !== "tsm" || !sheet.interactiveOwner || item.kind === "Bus") { return null; }
  const part = "pins" in item ? item : undefined;
  if (part && !part.pins.length) { return null; }
  const ordinal = part?.pins[pin - 1] ? pin : 1;
  const end = part ? { id: item.id, pin: ordinal } : { id: item.id };
  const labels = sheet.virtualLabels?.filter(binding => binding.end.id === item.id);
  const bindings = labels?.filter(binding => sameEnd(binding.end, end)) ?? [];
  const incoming = (sheet.virtualLinks ?? []).flatMap(({ from, to }) =>
    sameEnd(end, from) ? [endpointName(sheet, to)] : sameEnd(end, to) ? [endpointName(sheet, from)] : []);
  return <section className="connection-editor" aria-label="Virtual connections" onKeyDown={event => event.stopPropagation()}>
    <strong>Virtual connections</strong>
    {part ? <select aria-label="Connection pin" value={ordinal} onChange={event => onPinSelect?.(part.id, Number(event.target.value))}>
      {part.pins.map((_, index) =>
      {
        const { numbered, named } = pinPaths(part, index);
        const connections = labels?.filter(item => item.end.pin === index + 1).map(item => item.label).join(", ");
        return <option key={index} value={index + 1}>
          {numbered}{named && " · " + named}{connections && " → " + connections}
        </option>;
      })}
    </select> : <span>Wire <code>W{item.id}</code></span>}
    {(bindings.length ? bindings : [undefined]).map(binding =>
      <LabelField key={JSON.stringify([sheet.interactiveOwner, item.id, ordinal, binding?.id, binding?.label])}
        sheet={sheet} end={end} binding={binding} disabled={disabled} onEdit={onEdit} />)}
    {!!incoming.length && <p className="connection-peers">Connected to {incoming.join(", ")}</p>}
    <button type="button" disabled={disabled} onClick={() => onLabel(newLabel(sheet, end))}>Add label…</button>
    <details>
      <summary>How to connect</summary>
      <p>Use the same name on two or more pins or wires. Names are case-sensitive.</p>
      <p>To link directly, enter a wire ID such as <code>W12</code> or a pin path. Use <code>Q1.4</code> for pin number 4 and <code>Q1:4</code> for a pin named 4.</p>
      <p>Use the full reference for nested parts, such as <code>=U+A-S-Q1:OUT</code>. Use <code>@W12</code> to treat W12 as a name.</p>
    </details>
  </section>;
}

export function LabelInspector({ sheet, binding, disabled, onLabel, onEdit }: Pick<Props, "sheet" | "disabled" | "onLabel" | "onEdit"> & {
  binding: VirtualLabel;
})
{
  return <section className="connection-editor" aria-label="Net label properties">
    <strong>Net label</strong>
    <span>{endpointName(sheet, binding.end)} → <code>{binding.label}</code></span>
    {binding.error && <p role="alert">{binding.error}</p>}
    <button type="button" disabled={disabled} onClick={() => onLabel(editLabel(binding))}>Edit label…</button>
    <button type="button" disabled={disabled} onClick={() => onLabel(newLabel(sheet, binding.end))}>Add label…</button>
    <button type="button" disabled={disabled} onClick={() =>
      sheet.interactiveOwner && onEdit(labelEdit(sheet.interactiveOwner, editLabel(binding), ""))}>Remove label</button>
    <p>Drag the label to move its text. The connection stays on {endpointName(sheet, binding.end)}.</p>
  </section>;
}

export function NetLabelDialog({ sheet, target, busy, onClose, onApply }: {
  sheet: Snapshot; target: LabelTarget; busy: boolean; onClose: () => void; onApply: (label: string) => Promise<void>;
})
{
  const list = useId();
  const { end, existing } = target;
  const [value, setValue] = useState(existing?.label ?? "");
  const [error, setError] = useState(existing?.error ?? "");
  const apply = (text: string) => { void onApply(text).catch(reason => setError(String(reason))); };
  return <Dialog title={existing ? "Edit net label" : "Add net label"} className="net-label-dialog"
    busy={busy} error={error} onCancel={onClose} showHelp={false} helpAvailable={false}
    submitLabel={existing ? "Save label" : "Add label"} submitDisabled={!value.trim() || value.trim() === existing?.label}
    onSubmit={() => apply(value.trim())}
    actions={existing && <button type="button" disabled={busy} onClick={() => apply("")}>Remove label</button>}>
    <label>Net name or path on {endpointName(sheet, end)}
      <input value={value} list={list} placeholder="OUT" onChange={event => { setValue(event.target.value); setError(""); }} />
    </label>
    <datalist id={list}>{suggestions(sheet, end, value).map(path => <option key={path} value={path} />)}</datalist>
    <p>Matching names connect pins and wires. Names are case-sensitive. Add more labels to connect this point to multiple targets.</p>
    <p>Use <code>Q1.4</code> for pin number 4, <code>Q1:4</code> for a pin named 4 or <code>W12</code> for wire 12.</p>
  </Dialog>;
}
