import { useEffect, useRef, useState } from "react";
import { native, schematicTemplates, type CircuitTemplate, type TemplateAction } from "../bridge";
import { Icon } from "../Icon";
import { Dialog } from "../shared/Dialog";
import type { Snapshot } from "../types";
import { ToolPanel, type ToolDock } from "./ToolWindows";
import "./templates.css";

type Operation = { type: "create" } | { type: "rename" | "replace" | "remove"; entry: CircuitTemplate };
const titles = { create: "Save selection as template", rename: "Rename template", replace: "Replace template", remove: "Delete template" };
const labels = { create: "Save template", rename: "Rename", replace: "Replace", remove: "Delete" };
const counts = (parts: number, wires: number) => parts + (parts === 1 ? " component" : " components") +
  " · " + wires + (wires === 1 ? " wire" : " wires");

interface Props {
  dock: ToolDock; document: Snapshot; editable: boolean; place: (id: string) => Promise<void>;
}
export function Templates({ dock, document: sheet, editable, place }: Props) {
  const [items, setItems] = useState<CircuitTemplate[]>([]);
  const [search, setSearch] = useState("");
  const [error, setError] = useState("");
  const [dialog, open] = useState<Operation>();
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const request = useRef(0);
  const owner = sheet.interactiveOwner;
  const format = sheet.format === "tsc" ? "tsc" : "tsm";
  const ids = new Set(sheet.selected);
  const parts = sheet.parts.filter(part => ids.has(part.id)).length;
  const wires = sheet.wires.filter(wire => ids.has(wire.id)).length;
  const canSave = editable && !!owner && parts >= 2 && !busy;
  const query = search.trim().toLocaleLowerCase();
  const matches = items.filter(item => item.name.toLocaleLowerCase().includes(query));

  async function submit(action: TemplateAction) {
    const current = ++request.current;
    setBusy(true); setError("");
    try {
      const result = await schematicTemplates(action);
      if (request.current !== current) { return; }
      setItems(result.templates);
      if (action.type === "create" || action.type === "rename") { setSearch(""); }
      open(undefined);
    }
    catch (why) { if (request.current === current) { setError(String(why)); } }
    finally { if (request.current === current) { setBusy(false); } }
  }

  useEffect(() => {
    if (dock.visible && native) { void submit({ type: "list" }); }
  }, [dock.visible]);
  useEffect(() => { open(undefined); }, [owner]);

  function begin(action: Operation) {
    setName(action.type === "create" ? "" : action.entry.name);
    setError(""); open(action);
  }
  function apply() {
    if (!dialog || busy) { return; }
    if (dialog.type === "create" || dialog.type === "replace") {
      if (!canSave || !owner) { return; }
      void submit(dialog.type === "create" ? { type: "create", owner, name: name.trim() } :
        { type: "replace", id: dialog.entry.id, owner });
    } else if (dialog.type === "rename") { void submit({ type: "rename", id: dialog.entry.id, name: name.trim() }); }
    else { void submit({ type: "remove", id: dialog.entry.id }); }
  }
  return <ToolPanel dock={dock}>
    <div className="search-field"><Icon name="search" /><input type="search" aria-label="Find templates"
      placeholder="Find a template…" value={search} onChange={event => setSearch(event.target.value)} /></div>
    <div className="template-capture">
      <button type="button" disabled={!canSave} onClick={() => begin({ type: "create" })}>Save selection…</button>
      <p>{!native ? "Open TIARA on desktop to manage templates." : parts < 2 ?
        "Select at least two components and their wiring on the sheet." : "Selected · " + counts(parts, wires)}</p>
    </div>
    {error && !dialog && <div role="alert" className="template-error">{error}
      <button type="button" disabled={busy} onClick={() => void submit({ type: "list" })}>Retry</button></div>}
    <div className="template-list" aria-label="Saved templates" role="list" aria-busy={busy}>
      {matches.map(item => <section key={item.id} role="listitem" aria-label={item.name}>
        <strong>{item.name}</strong>
        <p>{item.format.toUpperCase()} · {counts(item.parts, item.wires)}</p>
        <div>
          <button type="button" className="place-template" disabled={!editable || !owner || busy || item.format !== format}
            title={item.format !== format ? "Open a " + item.format.toUpperCase() + " sheet to place this template" : undefined}
            onClick={() => void place(item.id)}>Place</button>
          <button type="button" disabled={busy} onClick={() => begin({ type: "rename", entry: item })}>Rename</button>
          <button type="button" disabled={!canSave} title="Replace with the current selection"
            onClick={() => begin({ type: "replace", entry: item })}>Replace</button>
          <button type="button" disabled={busy} onClick={() => begin({ type: "remove", entry: item })}>Delete</button>
        </div>
      </section>)}
      {!matches.length && !busy && !error && <p>{query ? "No matching templates." : "No local templates yet."}</p>}
    </div>
    {dialog && <Dialog title={titles[dialog.type]} busy={busy} showHelp={false} helpAvailable={false}
      error={error} submitLabel={labels[dialog.type]} onCancel={() => { open(undefined); setError(""); }} onSubmit={apply}
      submitDisabled={!name.trim() || ((dialog.type === "create" || dialog.type === "replace") && !canSave)}
      className="template-dialog">
      {dialog.type === "create" || dialog.type === "rename" ?
        <label>Template name<input maxLength={80} value={name} onChange={e => setName(e.target.value)} /></label> :
        <p>{dialog.type === "remove" ? "Delete" : "Replace"} <strong>{dialog.entry.name}</strong>
          {dialog.type === "replace" ? " with the current selection" : " from this computer"}? Placed copies stay unchanged.</p>}
      {(dialog.type === "create" || dialog.type === "replace") && <p>{counts(parts, wires)} selected.
        Internal wiring is included. Use this template on another {sheet.format === "tsc" ? "native TSC" : "TIARA draft"} sheet.</p>}
    </Dialog>}
  </ToolPanel>;
}
