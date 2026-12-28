import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { openWebsite } from "../bridge";
import { Icon } from "../Icon";
import { Dialog } from "../shared/Dialog";
import { fileMacro, ItemFields } from "./ItemFields";
import { RegistryTree } from "./RegistryTree";
import type { Action, Change, Item, Reply, Request, Row, View } from "./types";
import "./component-bar.css";

interface Props
{
  initial: View;
  onAction: (action: Action) => Promise<Reply>;
  onClose: () => void;
}

type Draft = { op: "create"; name: string } | Exclude<Change, { op: "remove" | "move" }>;
type Confirmation = { title: string; message: string; request: Request };

function validation(draft: Draft): string
{
  const name = "item" in draft ? draft.item.name : draft.name;
  if (!name.trim()) { return "Enter a name before applying."; }
  if ("item" in draft && draft.item.kind === "component")
  {
    const { handler, source, code, icon } = draft.item;
    if (!handler.trim() || !source.trim()) { return "Enter a handler and source."; }
    if (!Number.isInteger(code) || code < -2147483648 || code > 2147483647)
    { return "Enter a whole number between −2147483648 and 2147483647 for the component code."; }
    if (!Number.isInteger(icon) || icon < 0 || icon > 4294967295)
    { return "Enter a whole number between 0 and 4294967295 for the icon index."; }
  }
  return "";
}

function rowItem({ id: _id, ...item }: Row): Item
{
  return item;
}

function nextSelection(view: View, result: View, request: Request, selected?: number)
{
  const first = result.rows[0]?.id;
  if (request.kind !== "edit") { return first; }
  const { change } = request;
  if (change.op === "replace" || change.op === "move") { return change.id; }
  if (change.op === "remove")
  {
    const index = view.rows.findIndex(row => row.id === selected);
    return result.rows[index]?.id ?? result.rows.at(-1)?.id;
  }
  const existing = new Set(view.rows.map(row => row.id));
  return result.rows.find(row => !existing.has(row.id))?.id ?? first;
}

export function ComponentBarEditor({ initial, onAction, onClose }: Props)
{
  const [view, setView] = useState(initial);
  const [selected, setSelected] = useState(initial.rows[0]?.id);
  const [draft, setDraft] = useState<Draft>();
  const [fileName, setFileName] = useState("");
  const [showIcons, setShowIcons] = useState(true);
  const [confirm, setConfirm] = useState<Confirmation>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  const file = view.files.find(entry => entry.id === view.active);
  const row = view.rows.find(entry => entry.id === selected);
  const locked = !file || file.installed || !!file.issue;
  const editable = !locked && !!row && row.kind !== "include";
  const fields = draft ? ("item" in draft ? draft.item : undefined) : row && rowItem(row);

  function stage(next?: Draft)
  {
    setError("");
    setDraft(next);
  }
  function update(value: Item)
  {
    if (draft?.op === "add" && value.kind === "component") { stage({ ...draft, item: value }); }
    else if (draft?.op === "addGroup" && value.kind === "group") { stage({ ...draft, item: value }); }
    else if (row) { stage({ op: "replace", id: row.id, item: value }); }
  }
  async function send(request: Request)
  {
    if (running.current) { return; }
    running.current = true;
    setBusy(true); setError(""); setConfirm(undefined);
    try
    {
      const result = await onAction({ ...request, session: view.session, revision: view.revision });
      if (result.type !== "dialog") { onClose(); return; }
      setView(result.view);
      if (request.kind === "browse")
      {
        if (result.view.macro) { update(result.view.macro); }
        return;
      }
      if (request.kind === "create") { setFileName(""); }
      setSelected(nextSelection(view, result.view, request, selected));
      setDraft(undefined);
    }
    catch (why) { setError(String(why)); }
    finally { running.current = false; setBusy(false); }
  }
  function apply()
  {
    if (!draft) { return; }
    const reason = validation(draft);
    if (reason) { setError(reason); return; }
    void send(draft.op === "create" ? { kind: "create", name: draft.name } : { kind: "edit", change: draft });
  }
  function duplicate()
  {
    if (editable && row?.kind === "component") { stage({ op: "duplicate", id: row.id, name: row.name + "_copy" }); }
  }
  function add(shift: boolean)
  {
    if (!editable || !row) { return; }
    if (shift && row.kind === "component") { duplicate(); }
    else { stage({ op: "add", parent: row.id, item: view.templates[0]?.item ?? fileMacro() }); }
  }
  function remove()
  {
    if (!editable || !row || draft) { return; }
    setConfirm({ title: "Delete " + row.kind + "?", message: row.kind === "group"
      ? `Remove “${row.name}” and its components from this file?` : `Remove “${row.name}” from this group?`,
      request: { kind: "edit", change: { op: "remove", id: row.id } } });
  }
  function cancel()
  {
    if (draft || view.dirty)
    {
      setConfirm({ title: "Discard changes?", message: "Discard all unsaved changes in this editor?", request: { kind: "close" } });
    }
    else { void send({ kind: "close" }); }
  }
  const latestClose = useRef(cancel);
  latestClose.current = cancel;
  useEffect(() =>
  {
    let active = true;
    const unsubscribe = listen("tiara:component-bar-close-before-exit", () =>
    {
      if (active && !running.current) { latestClose.current(); }
    }).catch(why => { if (active) { setError(String(why)); } });
    return () => { active = false; void unsubscribe.then(stop => stop?.()); };
  }, []);
  const create = () => stage({ op: "create", name: fileName });
  const addGroup = () => stage({ op: "addGroup", item: { kind: "group", name: "", visible: true, icon: "" } });
  const title = draft?.op === "add" ? "New component" : draft?.op === "addGroup" ? "New group"
    : row?.kind === "group" ? "Group properties" : "Component properties";
  return <>
    <Dialog title="Component Bar Editor" className="component-bar-editor" busy={busy} error={error}
      initialFocus={file ? '[aria-selected="true"][role="treeitem"]' : ".bar-new-file"}
      submitDisabled={!!draft} onSubmit={() => void send({ kind: "save" })} onCancel={cancel}
      helpAvailable onHelp={() => void openWebsite("wiki").catch(why => setError(String(why)))}
      onKeyDown={event =>
      {
        if (!busy && draft && event.key === "Enter" && event.target instanceof HTMLInputElement && !event.nativeEvent.isComposing)
        {
          event.preventDefault(); apply();
        }
      }}
      actions={<span className="bar-state">{draft ? "Apply or revert the current edit." : view.dirty ? "OK saves changes to all files." : ""}</span>}>
      <div className="bar-files">
        <div role="tablist" aria-label="Registry files">
          {view.files.map(entry => <button key={entry.id} type="button" role="tab" disabled={!!draft}
            aria-selected={file?.id === entry.id} title={entry.installed ? "Installed · Read-only" : "Private catalogue"}
            onClick={() => { if (file?.id !== entry.id) { void send({ kind: "select", id: entry.id }); } }}>
            {entry.name}{entry.dirty && <span aria-label="Unsaved changes"> •</span>}
          </button>)}
        </div>
        <button type="button" disabled={!!draft} className="bar-new-file" onClick={create}>New file</button>
        <button type="button" disabled={!!draft || !file?.canDelete || file.installed}
          onClick={() => setConfirm({ title: "Delete file?", message: `Delete “${file?.name}” when you click OK?`, request: { kind: "deleteFile" } })}>Delete file</button>
      </div>
      <div className="bar-toolbar" role="group" aria-label="Registry tools">
        <button type="button" disabled={!!draft || locked} onClick={addGroup}><Icon name="open" />Add group</button>
        <button type="button" disabled={!!draft || !editable} title="Shift-click to duplicate a component" onClick={event => add(event.shiftKey)}><Icon name="circuit" />Add component</button>
        <button type="button" disabled={!!draft || !editable || row?.kind !== "component"} onClick={duplicate}><Icon name="copy" />Duplicate</button>
        <button type="button" disabled={!!draft || !editable} onClick={remove}>Delete</button>
        <span className="toolbar-spacer" />
        <button type="button" disabled={!!draft || !file || file.installed}
          onClick={() => setConfirm({ title: "Reset file?", message: `Discard staged changes to “${file?.name}” and reload the file?`, request: { kind: "reset" } })}>Reset</button>
        <button type="button" disabled={!!draft || locked} title="Load COMPREGY.bak into this private file"
          onClick={() => setConfirm({ title: "Restore defaults?", message: `Replace the contents of “${file?.name}” with COMPREGY.bak? OK saves the change.`, request: { kind: "defaults" } })}>Default</button>
      </div>
      <div className="bar-layout">
        <section className="bar-navigation">
          <div className="bar-caption"><h3>Component bar</h3>
            <label className="dialog-check"><input type="checkbox" checked={showIcons} onChange={event => setShowIcons(event.target.checked)} />Show icons</label>
          </div>
          {view.rows.length ? <RegistryTree key={file?.id} rows={view.rows} selected={row} showIcons={showIcons} disabled={!!draft}
            onSelect={id => { setSelected(id); setError(""); }} onDelete={remove} />
            : <p className="bar-note">{file?.issue ? "Registry unavailable." : file ? "No groups in this file." : "No registry files found."}</p>}
          <div className="bar-moves">
            {[true, false].map(up => <button key={String(up)} type="button" disabled={!!draft || !editable}
              onClick={() => row && void send({ kind: "edit", change: { op: "move", id: row.id, up } })}>
              {up ? "Move up" : "Move down"}</button>)}
          </div>
        </section>
        <section className="bar-inspector">
          {draft?.op === "create" ? <>
            <h3>New private file</h3>
            <p className="bar-note">Create a .tcr file in your user catalogue. Shared and installation folders are read-only.</p>
            <label>File name<input autoFocus placeholder="Workshop.tcr" value={draft.name} onChange={event =>
            {
              setFileName(event.target.value); stage({ ...draft, name: event.target.value });
            }} /></label>
          </> : draft?.op === "duplicate" ? <>
            <h3>Duplicate component</h3>
            <label>New component ID<input autoFocus value={draft.name} onChange={event => stage({ ...draft, name: event.target.value })} /></label>
          </> : <>
            {file?.installed && <p className="bar-note">Installed registry · Read-only. Choose New file to create a private component bar.</p>}
            {file?.issue && <p role="alert" className="bar-issue">{file.issue}</p>}
            {fields ? <>
              {fields.kind !== "include" && <h3>{title}</h3>}
              <ItemFields item={fields} view={view} readOnly={locked} onChange={update} onBrowse={() => void send({ kind: "browse" })} />
            </> : !file?.issue && !file?.installed && <>
              <h3>{file ? "Create your first group" : "Start a component bar"}</h3>
              <p className="bar-note">{file ? "Choose Add group, then add a component to it." : "Choose New file to start a private registry."}</p>
            </>}
          </>}
          {draft && <div className="bar-apply">
            <button type="button" onClick={() => stage()}>{draft.op === "create" ? "Close panel" : "Revert"}</button>
            <button type="button" className="primary" onClick={apply}>{draft.op === "create" ? "Create file" : "Apply"}</button>
          </div>}
        </section>
      </div>
    </Dialog>
    {confirm && <Dialog title={confirm.title} className="component-bar-confirm" busy={false} error="" showHelp={false}
      helpAvailable={false} initialFocus="footer button:not(.primary)" submitLabel="Yes" cancelLabel="No"
      onSubmit={() => void send(confirm.request)} onCancel={() => setConfirm(undefined)}>
      {confirm.message}
    </Dialog>}
  </>;
}
