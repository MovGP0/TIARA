import type { WindowDestination } from "./toolBus";
import { targetWindow } from "./WindowMenu";
import { useCallback, useEffect, useEffectEvent, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import type { Snapshot } from "../types";
import type { Camera } from "../geometry";
import { pythonDockId } from "../python-shell/dockId";
import { WindowHost } from "./ToolWindowHost";
import { CircuitPane } from "./CircuitPane";
import { desktop, watchDock } from "./ipc";
import { move, resize, type Layout, type Target, type Rect, type Group } from "./layout";
import { PanelState } from "./panelState";
import { usePanelWindows, type WindowPanel } from "./panelWindows";
import type { SourceId } from "../gerber/useSources";
import { TabStrip, type Tab, type Popup, type Preview } from "./TabStrip";
import { Rsx } from "../instruments/Rsx";
import { dock_ownership, dock_workspace } from "../wasm.ts";
import "./dock.css";

export interface EditorPanel extends Tab {
  id: "pcb" | "gerber" | "flowchart" | SourceId;
  window?: WindowPanel;
  onClose: () => void;
  render: (state: { visible: boolean; active: boolean }) => ReactNode;
}

interface Props {
  panels: EditorPanel[];
  activePanel?: EditorPanel["id"];
  sheet: Snapshot; busy: boolean; pythonActive: boolean;
  onActivate: (id?: string) => Promise<boolean>;
  onRefresh: (snapshot?: Snapshot) => void; onError: (message: string) => void;
  cameras: Map<string, Camera>; trail: ReactNode; children: ReactNode;
  python?: (props: {
    active: boolean; focused: boolean; detached: boolean; closeRequest: number;
    onTabState: (state: { name: string; dirty: boolean }) => void; onRedock: () => void;
  }) => ReactNode;
}

interface Groups {
  members: [string, string][];
  roster: { id: string; label: string }[];
}
type OwnershipCommand = { ReturnWindowCommand: string } | { MoveTabCommand: { id: string; target?: string } };
type DockCommand = { type: "ResizeEvent"; id: string; ratio: number } | { type: "SplitCommand" } & Target |
  { type: "DetachCommand"; target: string | null } | { type: "CloseCommand" | "UnsplitCommand" | "DismissCommand" };
interface WorkspaceResponse {
  layout: Layout; panes: { group: Group; rect: Rect; body: Rect }[]; bars: unknown[];
  source: string | null; circuits: string[]; combined: Group;
}

const initial: Layout = { id: "root", tabs: [], selected: "" };

export function DockSpace({ sheet, busy, panels, activePanel, onActivate, python, pythonActive, onRefresh, onError, cameras, children, trail }: Props) {
  const space = useRef<HTMLDivElement>(null);
  const serial = useRef(0);
  const [dimensions, measure] = useState({ width: 0, height: 0 });
  const [saved, setLayout] = useState<Layout>(initial);
  const [{ members, roster }, setGroups] = useState<Groups>({ members: [], roster: [] });
  const owners = Object.fromEntries(members);
  const floating = members.map(([id]) => id);
  function updateGroups(command: OwnershipCommand) {
    setGroups(previous => JSON.parse(dock_ownership(JSON.stringify(previous), JSON.stringify(command))));
  }
  const selected = (id: string) => floating.find(key => owners[key] === id);
  const returnBoard = useEffectEvent(() => {
    if (selected(owners.pcb) === "pcb") { windows.host("pcb")?.channel?.postMessage({ kind: "ReturnPanelCommand" }); }
    else { transfer("pcb", { kind: "main" }); }
  });
  const windows = usePanelWindows(panels, floating, useCallback(() => returnBoard(), []), onError);
  const [opening, setOpening] = useState(false);
  const [drag, preview] = useState<Preview>();
  const [menu, showMenu] = useState<Popup>();
  const [script, setScript] = useState({ name: "noname.py", dirty: false });
  const [closeRequest, closePython] = useState(0);
  const circuit = sheet.documentId ?? "preview";
  const active = activePanel ?? (pythonActive && python ? "python" : circuit);
  const tabs: Tab[] = sheet.documents?.length ? [...sheet.documents] : [{ id: circuit, name: sheet.name, modified: sheet.modified }];
  if (python) { tabs.push({ id: "python", name: script.name, modified: script.dirty }); }
  tabs.push(...panels);
  const panelIds = new Set<string>(panels.map(panel => panel.id));
  const byId = new Map(tabs.map(tab => [tab.id, tab]));
  const docked = tabs.filter(t => !floating.includes(t.id)).map(t => t.id);
  const { layout, panes, bars, combined, source: gerberSource, circuits }: WorkspaceResponse =
    JSON.parse(dock_workspace(JSON.stringify({ saved, docked, active, panels: [...panelIds], ...dimensions })));
  const current = panes.find(p => p.group.selected === active);
  const py = panes.find(p => p.group.selected === "python");
  const source = panes.find(p => p.group.tabs.includes(menu?.id ?? ""));
  const disabled = busy || opening;
  useEffect(() => {
    const panel = panels.find(p => p.id === active);
    if (!panel) { return; }
    function close(e: KeyboardEvent) {
      if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey || e.key.toLowerCase() !== "w") { return; }
      e.preventDefault();
      e.stopPropagation();
      if (!e.repeat && !disabled && !panel?.busy && !document.querySelector("dialog[open]")) { panel?.onClose(); }
    }
    window.addEventListener("keydown", close, true);
    return () => window.removeEventListener("keydown", close, true);
  }, [panels, active, disabled]);
  useLayoutEffect(() => {
    if (docked.length && JSON.stringify(layout) !== JSON.stringify(saved)) { setLayout(layout); }
  }, [layout, saved, docked.length]);
  useLayoutEffect(() => {
    const element = space.current!;
    const size = () => measure({ width: element.clientWidth, height: element.clientHeight });
    size();
    const observer = new ResizeObserver(size);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  const refresh = useEffectEvent((id: string) => { if (floating.includes(id)) { onRefresh(); } });
  useEffect(() => watchDock("refresh", refresh, onError), [onError]);
  function transfer(id: string, destination: WindowDestination) {
    if (destination.kind === "main") {
      windows.host(id)?.stop();
      if (id !== active && byId.has(id) && !busy) { void onActivate(id); }
    }
    const target = targetWindow(destination, "editor");
    updateGroups({ MoveTabCommand: { id, target } });
  }
  const restore = useEffectEvent((windowId: string, failed?: boolean) => {
    const ids = Object.keys(owners).filter(key => owners[key] === windowId);
    for (const id of ids) { windows.host(id)?.stop(); }
    updateGroups({ ReturnWindowCommand: windowId });
    if (failed) { return; }
    if (ids.length && !busy && byId.has(ids[0])) { void onActivate(ids[0]); }
    onRefresh();
  });
  const returnedGroup = useCallback((id: string, failed?: boolean) => restore(id, failed), []);
  function redock(id: string) { transfer(id, { kind: "main" }); }
  // An external Open/Close action can select a floating circuit. Return its view to the main workspace.
  useEffect(() => {
    for (const id of floating) {
      if (!byId.has(id) || id === active) { redock(id); }
    }
  }, [floating, active, sheet.documents, !!python]);

  function canDetach(id: string) { return desktop && byId.has(id); }

  async function detach(id: string, destination: WindowDestination = { kind: "new" }) {
    if (!canDetach(id) || disabled || floating.includes(id) || byId.get(id)?.busy ||
        document.querySelector("dialog[open]")) { return; }
    setOpening(true);
    try {
      // The main toolbar always addresses a local circuit. Never move a document by saving and reopening it.
      if (id === circuit || id === active) {
        const next = (id === "gerber" ? gerberSource : undefined)
          ?? circuits.find(key => key !== id);
        if (!await onActivate(next)) { return; }
      }
      windows.host(id)?.start();
      transfer(id, destination);
    }
    catch (why) {
      windows.host(id)?.stop();
      onError(String(why));
    }
    finally { setOpening(false); }
  }

  function place(id: string, target: Target) {
    const next = move(layout, id, target, "pane-" + (++serial.current));
    setLayout(next);
    if (id !== active) { void onActivate(id); }
  }
  useLayoutEffect(() => {
    if (!menu) { return; }
    const previous = document.activeElement;
    function dismiss(event: Event) {
      if (!(event.target instanceof Element && event.target.closest(".dock-menu"))) { showMenu(undefined); }
    }
    window.addEventListener("pointerdown", dismiss, true);
    window.addEventListener("blur", dismiss);
    return () => {
      window.removeEventListener("pointerdown", dismiss, true);
      window.removeEventListener("blur", dismiss);
      if (previous instanceof HTMLElement && previous.isConnected) { previous.focus(); }
    };
  }, [menu]);

  function command(action: DockCommand) {
    if (action.type === "ResizeEvent") { setLayout(resize(layout, action.id, action.ratio)); return; }
    showMenu(undefined);
    if (!menu) { return; }
    switch (action.type) {
      case "SplitCommand": place(menu.id, action); break;
      case "UnsplitCommand": setLayout(combined); break;
      case "DetachCommand": void detach(menu.id, action.target ? { kind: "window", id: action.target } : { kind: "new" }); break;
      case "CloseCommand": byId.get(menu.id)?.onClose?.(); break;
    }
  }
  const target = panes.find(p => p.group.id === drag?.target?.group);
  const next = source && panes[(panes.indexOf(source) + 1) % panes.length];
  return <div ref={space} className="dock-space" data-split={bars.length > 0 || undefined}>
    {roster.map(({ id }) => {
      const members = tabs.filter(t => owners[t.id] === id);
      const session = selected(id);
      if (!session) { return null; }
      const items = members.map(t => ({ session: t.id, label: t.name + (t.modified ? " •" : "") }));
      const channel = session === "python" ? pythonDockId : windows.host(session)?.token;
      return <WindowHost key={id} id={id} layout={{ session, channel, tabs: items, windows: roster }} current
        returned={returnedGroup} report={onError} select={key => transfer(key, { kind: "window", id })} move={transfer} />;
    })}
    {panes.map(({ group, rect }) => <div key={group.id} className="dock-group" style={rect}
      data-dock-group={group.id} data-primary={group.selected === active}>
      <TabStrip tabs={group.tabs.map(id => byId.get(id)!)} primary={group.selected === active} selected={group.selected}
        disabled={disabled} onSelect={id => void onActivate(id)} closePython={() => closePython(n => n + 1)}
        preview={preview} menu={showMenu} drop={({ id, target, outside }) => {
          if (disabled) { return; }
          if (outside) { void detach(id); }
          else if (target) { place(id, target); }
        }}>{group.selected === active && trail}</TabStrip>
      {group.selected && group.selected !== active && group.selected !== "python" && !panelIds.has(group.selected) &&
        <CircuitPane id={group.selected} onActivate={() => void onActivate(group.selected)}
          onChanged={onRefresh} initialCamera={cameras.get(group.selected)} onCameraChange={c => cameras.set(group.selected, c)} />}
    </div>)}
    <div className="dock-content" data-dock-group={current?.group.id} hidden={!current || active !== circuit} style={current?.body}>
      {children}
    </div>
    {panels.map(panel => {
      if (floating.includes(panel.id) && panel.window) { return null; }
      const pane = panes.find(p => p.group.selected === panel.id);
      const focused = active === panel.id;
      function activate() { if (pane && !focused && !disabled) { void onActivate(panel.id); } }
      return <div key={panel.id} id={panel.id + "-editor"} className="dock-content" data-dock-group={pane?.group.id}
        style={pane?.body} data-projected={!!owners[panel.id] || undefined} aria-hidden={owners[panel.id] ? true : undefined} hidden={!pane && !owners[panel.id]} onPointerDownCapture={activate} onFocusCapture={activate}>
        <PanelState.Provider value={windows.state(panel.window)}>
          {panel.render({ active: focused, visible: !!pane || !!owners[panel.id] })}
        </PanelState.Provider>
      </div>;
    })}
    {python && <div className="dock-content" data-dock-group={py?.group.id} hidden={!py} style={py?.body}
      onFocusCapture={() => { if (py && !pythonActive) { void onActivate("python"); } }}>
      {python({ active: !!py, focused: pythonActive, detached: floating.includes("python"), closeRequest,
        onTabState: setScript, onRedock: () => redock("python") })}
    </div>}
    <Rsx view="DockOverlay" send={command} snapshot={{
      bars,
      drag: drag && { ...drag, name: byId.get(drag.id)?.name, rect: target?.rect, zone: drag.target?.zone },
      menu: menu && source && {
        ...menu, source: source.group.id, count: source.group.tabs.length,
        next: next !== source ? next?.group.id : undefined, windows: canDetach(menu.id) ? roster : undefined,
        panel: panelIds.has(menu.id), busy: byId.get(menu.id)?.busy, disabled,
      },
    }} />
  </div>;
}
