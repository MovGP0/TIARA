import { useMemo, useRef, useState, type DragEvent, type KeyboardEvent } from "react";
import { groupScope } from "../groupScope";
import { Icon } from "../Icon";
import { Dialog } from "../shared/Dialog";
import type { Edit, SchematicGroup, Snapshot } from "../types";
import { ToolPanel, type ToolDock } from "./ToolWindows";
import "./groups.css";

type Props = { dock: ToolDock; sheet: Snapshot; editable: boolean; edit: (action: Edit) => Promise<void> };
type Move = { group: SchematicGroup } | { parts: number[]; parent: number | null };
type Action = { type: "create" } | { type: "rename" | "delete"; group: SchematicGroup } | { type: "move"; source: Move };

function hierarchy(sheet: Snapshot)
{
  const scope = groupScope(sheet);
  const children = new Map<number | null, SchematicGroup[]>();
  const byId = new Map(scope.groups.map(group => [group.id, group]));
  for (const group of scope.groups)
  {
    const parent = group.parent ?? null;
    const rows = children.get(parent) ?? [];
    rows.push(group);
    children.set(parent, rows);
  }
  const owners = new Map<number, number>();
  const paths = new Map<number, string>();
  function visit(parent: number | null, path: string)
  {
    for (const group of children.get(parent) ?? [])
    {
      const name = path + group.name;
      paths.set(group.id, name);
      for (const id of group.members) { owners.set(id, group.id); }
      visit(group.id, name + " / ");
    }
  }
  visit(null, "");
  const parts = new Map<number | null, Snapshot["parts"]>();
  for (const part of sheet.parts)
  {
    const parent = owners.get(part.id) ?? null;
    const rows = parts.get(parent) ?? [];
    rows.push(part);
    parts.set(parent, rows);
  }
  return { ...scope, children, byId, parts, paths };
}

export function Groups({ dock, sheet, editable, edit }: Props)
{
  return <ToolPanel dock={dock}>
    {dock.visible && (sheet.format === "tsm"
      ? <GroupTree key={sheet.interactiveOwner ?? sheet.documentId} sheet={sheet} editable={editable} edit={edit} />
      : <p className="groups-help">Open a TIARA draft to manage groups.</p>)}
  </ToolPanel>;
}

function GroupTree({ sheet, editable, edit }: Omit<Props, "dock">)
{
  const tree = useMemo(() => hierarchy(sheet), [sheet]);
  const active = tree.active?.id ?? null;
  const [dialog, open] = useState<Action>();
  const [name, setName] = useState("");
  const [target, setTarget] = useState<number | null>(null);
  const [collapsed, setCollapsed] = useState(new Set<number | null>());
  const drag = useRef<Move | undefined>(undefined);
  const [over, setOver] = useState<number | null>();
  const selected = new Set(sheet.selected);
  const direct = (tree.parts.get(active) ?? []).filter(part => selected.has(part.id)).map(part => part.id);
  const move: Move | undefined = direct.length ? { parts: direct, parent: active } :
    tree.active ? { group: tree.active } : undefined;

  function canMove(source: Move, destination: number | null)
  {
    if ("parts" in source) { return source.parent !== destination; }
    if ((source.group.parent ?? null) === destination) { return false; }
    let parent = destination;
    while (parent != null)
    {
      if (parent === source.group.id) { return false; }
      parent = tree.byId.get(parent)?.parent ?? null;
    }
    return true;
  }
  function show(id: number | null, expand: boolean)
  {
    setCollapsed(previous => {
      const next = new Set(previous);
      if (expand) { next.delete(id); } else { next.add(id); }
      return next;
    });
  }
  function transfer(source: Move, destination: number | null)
  {
    if (!editable || !canMove(source, destination)) { return; }
    show(destination, true);
    void edit("parts" in source ? { type: "assignGroup", ids: source.parts, target: destination }
      : { type: "reparentGroup", id: source.group.id, parent: destination });
  }
  function start(event: DragEvent, source: Move)
  {
    drag.current = source;
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("application/x-tiara-group", "move");
  }
  function clear() { drag.current = undefined; setOver(undefined); }
  function begin(action: Action)
  {
    setName(action.type === "rename" ? action.group.name : "");
    if (action.type === "move")
    {
      const first = [null, ...tree.paths.keys()].find(id => canMove(action.source, id));
      setTarget(first ?? null);
    }
    open(action);
  }
  const naming = dialog?.type === "create" || dialog?.type === "rename";
  const duplicate = naming && (tree.children.get(dialog.type === "create" ? active : dialog.group.parent ?? null) ?? [])
    .some(group => (dialog.type !== "rename" || group.id !== dialog.group.id) &&
      group.name.toLowerCase() === name.trim().toLowerCase());
  function submit()
  {
    if (!editable || !dialog) { return; }
    open(undefined);
    if (dialog.type === "create")
    {
      show(active, true);
      void edit({ type: "createGroup", parent: active, name: name.trim() });
    }
    else if (dialog.type === "rename") { void edit({ type: "renameGroup", id: dialog.group.id, name: name.trim() }); }
    else if (dialog.type === "delete") { void edit({ type: "deleteGroup", id: dialog.group.id }); }
    else if (dialog.type === "move") { transfer(dialog.source, target); }
  }
  function navigate(event: KeyboardEvent<HTMLDivElement>)
  {
    if (!["ArrowDown", "ArrowUp", "Home", "End", "ArrowLeft", "ArrowRight"].includes(event.key)) { return; }
    event.preventDefault(); event.stopPropagation();
    const rows = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('[role="treeitem"]')];
    const index = rows.indexOf(event.target as HTMLButtonElement);
    if (index < 0) { return; }
    const row = rows[index];
    const id = row.dataset.groupDrop;
    if (id && (event.key === "ArrowLeft" || event.key === "ArrowRight"))
    {
      show(id === "root" ? null : Number(id), event.key === "ArrowRight");
      return;
    }
    const next = event.key === "Home" ? 0 : event.key === "End" ? rows.length - 1 :
      index + (event.key === "ArrowUp" ? -1 : 1);
    rows[next]?.focus();
  }
  function branch(group: SchematicGroup | undefined, depth: number): React.ReactNode
  {
    const id = group?.id ?? null;
    const open = !collapsed.has(id);
    const canExpand = tree.children.has(id) || tree.parts.has(id);
    const label = group?.name ?? "All";
    return <div key={id ?? "root"}>
      <div className="groups-row" style={{ paddingLeft: depth * 12 }}>
        <button type="button" className="groups-toggle" aria-label={(open ? "Collapse " : "Expand ") + label}
          aria-expanded={open} disabled={!canExpand} tabIndex={-1} onClick={() => show(id, !open)}><Icon name="chevron" /></button>
        <button type="button" role="treeitem" aria-level={depth + 1} aria-selected={active === id}
          aria-expanded={canExpand ? open : undefined} aria-label={label} title={label} disabled={!editable}
          data-group-drop={id ?? "root"} data-sheet-owner={sheet.interactiveOwner} data-over={over === id}
          draggable={editable && !!group} onDragStart={event => group && start(event, { group })} onDragEnd={clear}
          onDragOver={event => {
            if (editable && drag.current && canMove(drag.current, id))
            {
              event.preventDefault(); event.dataTransfer.dropEffect = "move"; setOver(id);
            }
          }} onDragLeave={() => setOver(undefined)}
          onDrop={event => { event.preventDefault(); if (drag.current) { transfer(drag.current, id); } clear(); }}
          onClick={() => { show(id, true); void edit({ type: "focusGroup", id }); }}>
          <Icon name="groups" /><span>{label}</span><small>{group?.members.length ?? sheet.parts.length + sheet.wires.length}</small>
        </button>
      </div>
      {open && <>
        {tree.children.get(id)?.map(child => branch(child, depth + 1))}
        {tree.parts.get(id)?.map(part => <div key={part.id} className="groups-row" style={{ paddingLeft: depth * 12 + 30 }}>
          <button type="button" role="treeitem" aria-level={depth + 2} aria-selected={selected.has(part.id)}
            disabled={!editable} title={part.label + " · " + part.kind} draggable={editable} data-group-part={part.id}
            onDragStart={event => start(event, { parts: direct.includes(part.id) ? direct : [part.id], parent: id })} onDragEnd={clear}
            onClick={async () => {
              if (id !== active) { await edit({ type: "focusGroup", id }); }
              await edit({ type: "select", id: part.id });
            }}>
            <Icon name="circuit" /><span>{part.label || part.kind}</span><small>{part.kind}</small>
          </button>
        </div>)}
      </>}
    </div>;
  }
  return <>
    <div className="groups-actions">
      <button type="button" disabled={!editable} onClick={() => begin({ type: "create" })}>New group…</button>
      <button type="button" disabled={!editable || !tree.canGroup} onClick={() => void edit({ type: "group" })}>Group selection</button>
    </div>
    <div role="tree" aria-label="Schematic groups" className="groups-tree" onKeyDown={navigate}>{branch(undefined, 0)}</div>
    <div className="groups-actions">
      <button type="button" disabled={!editable || !move || ![null, ...tree.paths.keys()].some(id => canMove(move, id))}
        onClick={() => move && begin({ type: "move", source: move })}>Move to…</button>
      <button type="button" disabled={!editable || !tree.active}
        onClick={() => tree.active && begin({ type: "rename", group: tree.active })}>Rename…</button>
      <button type="button" disabled={!editable || !tree.active}
        onClick={() => tree.active && begin({ type: "delete", group: tree.active })}>Delete group…</button>
    </div>
    <p className="groups-help">Choose a group to edit its contents. Drag components or groups onto another group or All.</p>
    {dialog && <Dialog title={{ create: "New group", rename: "Rename group", delete: "Delete group", move: "Move to group" }[dialog.type]}
      className="groups-dialog" showHelp={false} helpAvailable={false} error={duplicate ? "Choose a unique name at this level." : ""}
      busy={!editable} submitLabel={{ create: "Create", rename: "Rename", delete: "Delete group", move: "Move" }[dialog.type]}
      submitDisabled={naming && (!name.trim() || duplicate)} onSubmit={submit} onCancel={() => open(undefined)}>
      {dialog.type === "delete" ? <p>Remove <strong>{dialog.group.name}</strong>? Its contents move to the parent. Wiring stays connected.</p>
        : dialog.type === "move" ? <label>Destination<select value={target ?? "root"} onChange={event =>
          setTarget(event.target.value === "root" ? null : Number(event.target.value))}>
          {[null, ...tree.paths.keys()].filter(id => canMove(dialog.source, id)).map(id =>
            <option key={id ?? "root"} value={id ?? "root"}>{id == null ? "All" : tree.paths.get(id)}</option>)}
        </select></label>
        : <label>Group name<input value={name} onChange={event => setName(event.target.value)} maxLength={128} /></label>}
    </Dialog>}
  </>;
}
