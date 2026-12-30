import { useEffect, useMemo, useRef, useState } from "react";
import { native, schematicTemplates, type CircuitTemplate, type TemplateAction } from "../bridge";
import { Icon } from "../Icon";
import { Dialog } from "../shared/Dialog";
import type { Snapshot } from "../types";
import { ToolPanel, type ToolDock } from "./ToolWindows";
import { createPreviewQueue, TemplatePreview } from "./TemplatePreview";
import "./templates.css";

type Operation = { type: "create" } | { type: "rename" | "replace" | "remove" | "saveChanges"; entry: CircuitTemplate };
const titles = { create: "Save selection as template", rename: "Rename template", replace: "Replace template",
  remove: "Delete template", saveChanges: "Save template edits" };
const labels = { create: "Save template", rename: "Rename", replace: "Replace", remove: "Delete", saveChanges: "Save edits" };
const pageSize = 20;
const counts = (parts: number, wires: number) => parts + (parts === 1 ? " component" : " components") +
  " · " + wires + (wires === 1 ? " wire" : " wires");

interface Props {
  dock: ToolDock; document: Snapshot; editable: boolean; place: (id: string) => Promise<void>;
  edit: (entry: CircuitTemplate) => Promise<void>; editing?: CircuitTemplate; saved: (entry: CircuitTemplate) => void;
}
export function Templates({ dock, document: sheet, editable, place, edit, editing, saved }: Props) {
  const [items, setItems] = useState<CircuitTemplate[]>([]);
  const [queue] = useState(createPreviewQueue);
  const [loaded, setLoaded] = useState(false);
  const [page, setPage] = useState(0);
  const list = useRef<HTMLDivElement>(null);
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
  const canEdit = editable && !!owner && !busy;
  const canSave = canEdit && parts >= 2;
  const stale = editing && loaded && !items.some(entry => entry.id === editing.id);
  const canSaveEdits = editing && loaded && !stale && editing.format === format &&
    editable && !!owner && sheet.parts.length >= 2 && !busy;
  const query = search.trim().toLocaleLowerCase();
  const matches = useMemo(() => {
    if (!query) { return items; }
    const terms = query.split(/\s+/);
    return items.filter(item => {
      const text = item.name.toLocaleLowerCase() + " " + item.format;
      return terms.every(term => text.includes(term));
    });
  }, [items, query]);
  const start = Math.min(page, Math.max(0, Math.ceil(matches.length / pageSize) - 1)) * pageSize;
  useEffect(() => { list.current?.scrollTo(0, 0); }, [query, start]);

  async function submit(action: TemplateAction) {
    const current = ++request.current;
    setBusy(true); setError("");
    try {
      const result = await schematicTemplates(action);
      if (request.current !== current) { return; }
      setItems(result.templates);
      setLoaded(true);
      if (action.type === "create" || action.type === "rename") {
        setSearch("");
        const index = result.templates.findIndex(item => item.name === action.name);
        setPage(Math.max(0, Math.floor(index / pageSize)));
      }
      if (action.type === "saveChanges") {
        if (!result.updated) { throw new Error("The new template revision could not be verified. Reload the templates."); }
        saved(result.updated);
      }
      open(undefined);
    }
    catch (why) { if (request.current === current) { setError(String(why)); } }
    finally { if (request.current === current) { setBusy(false); } }
  }

  useEffect(() => {
    if (dock.visible && native) { void submit({ type: "list" }); }
    else { setLoaded(false); }
  }, [dock.visible]);
  useEffect(() => { open(undefined); }, [owner, editing?.id]);

  async function editTemplate(entry: CircuitTemplate) {
    if (!canEdit) { return; }
    setBusy(true); setError("");
    try { await edit(entry); }
    catch (why) { setError(String(why)); }
    finally { setBusy(false); }
  }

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
    } else if (dialog.type === "saveChanges") {
      if (!canSaveEdits || !owner || editing?.id !== dialog.entry.id) { return; }
      void submit({ type: "saveChanges", id: dialog.entry.id, owner });
    } else if (dialog.type === "rename") { void submit({ type: "rename", id: dialog.entry.id, name: name.trim() }); }
    else { void submit({ type: "remove", id: dialog.entry.id }); }
  }
  return <ToolPanel dock={dock}>
    <div className="search-field"><Icon name="search" /><input type="search" aria-label="Find templates"
      placeholder="Find by name or format…" value={search} onChange={event => { setSearch(event.target.value); setPage(0); }} /></div>
    {editing && <div className="template-editing">
      <strong>Editing · {editing.name}</strong>
      {stale ? <p role="alert">This template changed or was deleted. Save your selection as a new template to keep your work.</p>
        : <p>Whole sheet · {counts(sheet.parts.length, sheet.wires.length)}</p>}
      <button type="button" disabled={!canSaveEdits} onClick={() => begin({ type: "saveChanges", entry: editing })}>
        <Icon name="save" />Save edits</button>
    </div>}
    <div className="template-capture">
      <button type="button" disabled={!canSave} onClick={() => begin({ type: "create" })}>Save selection…</button>
      <p>{!native ? "Open TIARA on desktop to manage templates." : parts < 2 ?
        "Select at least two components and their wiring on the sheet." : "Selected · " + counts(parts, wires)}</p>
    </div>
    {error && !dialog && <div role="alert" className="template-error">{error}
      <button type="button" disabled={busy} onClick={() => void submit({ type: "list" })}>Retry</button></div>}
    <div ref={list} className="template-list" aria-label="Saved templates" role="list" aria-busy={busy}>
      {dock.visible && loaded && matches.slice(start, start + pageSize).map(item =>
        <section key={item.id} role="listitem" aria-label={item.name} data-editing={editing?.id === item.id}>
        <strong>{item.name}</strong>
        <p>{item.format.toUpperCase()} · {counts(item.parts, item.wires)}</p>
        <TemplatePreview item={item} queue={queue} busy={busy} canEdit={canEdit} edit={() => void editTemplate(item)} />
        <div className="template-actions">
          <button type="button" className="place-template" disabled={!editable || !owner || busy || item.format !== format}
            title={item.format !== format ? "Open a " + item.format.toUpperCase() + " sheet to place this template" : undefined}
            onClick={() => void place(item.id)}>Place</button>
          <button type="button" disabled={!canEdit} title="Open in a separate editor tab"
            onClick={() => void editTemplate(item)}>Edit</button>
          <button type="button" disabled={busy} onClick={() => begin({ type: "rename", entry: item })}>Rename</button>
          <button type="button" disabled={!canSave} title="Replace with the current selection"
            onClick={() => begin({ type: "replace", entry: item })}>Replace</button>
          <button type="button" disabled={busy} onClick={() => begin({ type: "remove", entry: item })}>Delete</button>
        </div>
      </section>)}
      {!matches.length && !busy && !error && <p>{query ? "No matching templates." : "No local templates yet."}</p>}
    </div>
    {loaded && matches.length > pageSize && <div className="template-pages">
      <button type="button" aria-label="Previous templates" disabled={!start} onClick={() => setPage(start / pageSize - 1)}>‹</button>
      <span>{start + 1}–{Math.min(start + pageSize, matches.length)} of {matches.length}</span>
      <button type="button" aria-label="Next templates" disabled={start + pageSize >= matches.length}
        onClick={() => setPage(start / pageSize + 1)}>›</button>
    </div>}
    {dialog && <Dialog title={titles[dialog.type]} busy={busy} showHelp={false} helpAvailable={false}
      error={error} submitLabel={labels[dialog.type]} onCancel={() => { open(undefined); setError(""); }} onSubmit={apply}
      submitDisabled={!name.trim() || ((dialog.type === "create" || dialog.type === "replace") && !canSave)
        || (dialog.type === "saveChanges" && !canSaveEdits)}
      className="template-dialog">
      {dialog.type === "create" || dialog.type === "rename" ?
        <label>Template name<input maxLength={80} value={name} onChange={e => setName(e.target.value)} /></label> :
        dialog.type === "saveChanges" ? <p>Save the entire sheet to <strong>{dialog.entry.name}</strong>?
          {" "}{counts(sheet.parts.length, sheet.wires.length)}. Placed copies stay unchanged.</p> :
        <p>{dialog.type === "remove" ? "Delete" : "Replace"} <strong>{dialog.entry.name}</strong>
          {dialog.type === "replace" ? " with the current selection" : " from this computer"}? Placed copies stay unchanged.</p>}
      {(dialog.type === "create" || dialog.type === "replace") && <p>{counts(parts, wires)} selected.
        Internal wiring is included. Use this template on another {sheet.format === "tsc" ? "native TSC" : "TIARA draft"} sheet.</p>}
    </Dialog>}
  </ToolPanel>;
}
