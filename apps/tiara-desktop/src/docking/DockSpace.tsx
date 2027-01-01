import type { WindowDestination } from "./toolBus";
import { destinations, targetWindow } from "./WindowMenu";
import { useCallback, useEffect, useEffectEvent, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import type { Snapshot } from "../types";
import type { Camera } from "../geometry";
import { pythonDockId } from "../python-shell/dockId";
import { WindowHost } from "./ToolWindowHost";
import { CircuitPane } from "./CircuitPane";
import { desktop, watchDock } from "./ipc";
import { geometry, groups, move, reconcile, resize, type Layout, type Target } from "./layout";
import { PanelState } from "./panelState";
import { usePanelWindows, type WindowPanel } from "./panelWindows";
import { isSource, type SourceId } from "../gerber/useSources";
import { TabStrip, type Tab, type Popup, type Preview } from "./TabStrip";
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

const initial: Layout = { id: "root", tabs: [], selected: "" };

export function DockSpace({ sheet, busy, panels, activePanel, onActivate, python, pythonActive, onRefresh, onError, cameras, children, trail }: Props) {
  const space = useRef<HTMLDivElement>(null);
  const popup = useRef<HTMLDivElement>(null);
  const serial = useRef(0);
  const [dimensions, measure] = useState({ width: 0, height: 0 });
  const [saved, setLayout] = useState<Layout>(initial);
  // One entry per document. The most recently selected member leads each group.
  const [{ owners, roster }, setGroups] = useState<{
    owners: Record<string, string>; roster: { id: string; label: string }[];
  }>({ owners: {}, roster: [] });
  const floating = Object.keys(owners);
  function updateGroups(change: (previous: typeof owners) => typeof owners) {
    setGroups(previous => {
      const owners = change(previous.owners);
      const live = new Set(Object.values(owners));
      const roster = previous.roster.filter(w => live.has(w.id));
      for (const id of live) {
        if (roster.some(w => w.id === id)) { continue; }
        let number = 1;
        while (roster.some(w => w.label === "Editor " + number)) { number++; }
        roster.push({ id, label: "Editor " + number });
      }
      return { owners, roster };
    });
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
  let layout = reconcile(saved, docked, active);
  if (isSource(active) && !groups(saved).some(group => group.tabs.includes(active))) {
    const viewer = groups(layout).find(group => group.tabs.includes("gerber"));
    const editor = groups(layout).find(group => group.tabs.some(id => id !== active && isSource(id)));
    if (editor || viewer) {
      const target = editor ? { group: editor.id, zone: "center" as const } : { group: viewer!.id, zone: "right" as const };
      layout = move(layout, active, target, "pane-" + active);
      if (!editor) { layout = reconcile(layout, docked, "gerber"); }
    }
  }
  const { panes, bars } = geometry(layout, dimensions.width, dimensions.height);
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
    if (layout !== saved && docked.length) { setLayout(layout); }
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
    updateGroups(previous => {
      const remaining = { ...previous };
      delete remaining[id];
      return target === undefined ? remaining : { [id]: target, ...remaining };
    });
  }
  const restore = useEffectEvent((windowId: string, failed?: boolean) => {
    const ids = Object.keys(owners).filter(key => owners[key] === windowId);
    for (const id of ids) { windows.host(id)?.stop(); }
    updateGroups(previous => Object.fromEntries(Object.entries(previous).filter(([, owner]) => owner !== windowId)));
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
        const next = (id === "gerber" ? panes.find(pane => isSource(pane.group.selected))?.group.selected : undefined)
          ?? docked.find(key => key !== id && key !== "python" && !panelIds.has(key));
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
    if (!menu || !popup.current) { return; }
    const element = popup.current;
    element.style.left = Math.max(4, Math.min(menu.x, window.innerWidth - element.offsetWidth - 5)) + "px";
    element.style.top = Math.max(4, Math.min(menu.y, window.innerHeight - element.offsetHeight - 5)) + "px";
    const previous = document.activeElement;
    element.querySelector<HTMLElement>("button:enabled")?.focus();
    function dismiss(event: Event) {
      if (!element.contains(event.target as Node)) { showMenu(undefined); }
    }
    window.addEventListener("pointerdown", dismiss, true);
    window.addEventListener("blur", dismiss);
    return () => {
      window.removeEventListener("pointerdown", dismiss, true);
      window.removeEventListener("blur", dismiss);
      if (previous instanceof HTMLElement && previous.isConnected) { previous.focus(); }
    };
  }, [menu]);

  function option(label: string, action: () => void, unavailable = false) {
    return <button key={label} type="button" role="menuitem" disabled={unavailable || disabled}
      onClick={() => { showMenu(undefined); action(); }}>{label}</button>;
  }
  const order = panes.flatMap(p => p.group.tabs);
  const target = panes.find(p => p.group.id === drag?.target?.group);
  const next = source && panes[(panes.indexOf(source) + 1) % panes.length];
  const body = (pane: typeof current) => pane && { ...pane.rect, top: pane.rect.top + 41, height: Math.max(0, pane.rect.height - 41) };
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
        space={space} preview={preview} menu={showMenu} drop={({ id, target, outside }) => {
          if (disabled) { return; }
          if (outside) { void detach(id); }
          else if (target) { place(id, target); }
        }}>{group.selected === active && trail}</TabStrip>
      {group.selected && group.selected !== active && group.selected !== "python" && !panelIds.has(group.selected) &&
        <CircuitPane id={group.selected} onActivate={() => void onActivate(group.selected)}
          onChanged={onRefresh} initialCamera={cameras.get(group.selected)} onCameraChange={c => cameras.set(group.selected, c)} />}
    </div>)}
    <div className="dock-content" data-dock-group={current?.group.id} hidden={!current || active !== circuit} style={body(current)}>
      {children}
    </div>
    {panels.map(panel => {
      if (floating.includes(panel.id) && panel.window) { return null; }
      const pane = panes.find(p => p.group.selected === panel.id);
      const focused = active === panel.id;
      function activate() { if (pane && !focused && !disabled) { void onActivate(panel.id); } }
      return <div key={panel.id} id={panel.id + "-editor"} className="dock-content" data-dock-group={pane?.group.id}
        style={body(pane)} data-projected={!!owners[panel.id] || undefined} aria-hidden={owners[panel.id] ? true : undefined} hidden={!pane && !owners[panel.id]} onPointerDownCapture={activate} onFocusCapture={activate}>
        <PanelState.Provider value={windows.state(panel.window)}>
          {panel.render({ active: focused, visible: !!pane || !!owners[panel.id] })}
        </PanelState.Provider>
      </div>;
    })}
    {python && <div className="dock-content" data-dock-group={py?.group.id} hidden={!py} style={body(py)}
      onFocusCapture={() => { if (py && !pythonActive) { void onActivate("python"); } }}>
      {python({ active: !!py, focused: pythonActive, detached: floating.includes("python"), closeRequest,
        onTabState: setScript, onRedock: () => redock("python") })}
    </div>}
    {bars.map(({ split, bounds, rect }) => {
      const row = split.axis === "x";
      return <div key={split.id} role="separator" aria-label="Resize editor groups" className="dock-divider"
        aria-valuemin={15} aria-valuemax={85} aria-valuenow={Math.round(100 * split.ratio)} tabIndex={0}
        aria-orientation={row ? "vertical" : "horizontal"} style={rect}
        onPointerDown={e => { if (e.button === 0) { e.currentTarget.setPointerCapture(e.pointerId); } }}
        onPointerMove={e => {
          if (!e.currentTarget.hasPointerCapture(e.pointerId)) { return; }
          const frame = space.current!.getBoundingClientRect();
          setLayout(resize(layout, split.id, row ? (e.clientX - frame.left - bounds.left) / bounds.width :
            (e.clientY - frame.top - bounds.top) / bounds.height));
        }}
        onDoubleClick={() => setLayout(resize(layout, split.id, 0.5))}
        onKeyDown={e => {
          const delta = ({ ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 } as Record<string, number>)[e.key];
          if (delta) { e.preventDefault(); e.stopPropagation(); setLayout(resize(layout, split.id, split.ratio + delta * 0.05)); }
        }} />;
    })}
    {drag && <>
      {target && <div className="dock-preview" style={target.rect}><div data-zone={drag.target?.zone} /></div>}
      <div className="dock-ghost" style={{ left: drag.x + 12, top: drag.y + 12 }}>{byId.get(drag.id)?.name}</div>
    </>}
    {menu && source && <div ref={popup} role="menu" aria-label="Tab actions" className="dock-menu"
      onKeyDown={e => {
        e.stopPropagation();
        if (e.key === "Escape" || e.key === "Tab") { e.preventDefault(); showMenu(undefined); return; }
        const items = [...e.currentTarget.querySelectorAll<HTMLButtonElement>("button:enabled")];
        if (!items.length || !["ArrowDown", "ArrowUp"].includes(e.key)) { return; }
        e.preventDefault();
        const i = items.indexOf(e.target as HTMLButtonElement);
        items[(i + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length].focus();
      }}>
      {option("Split right", () => place(menu.id, { group: source.group.id, zone: "right" }), source.group.tabs.length < 2)}
      {option("Split down", () => place(menu.id, { group: source.group.id, zone: "bottom" }), source.group.tabs.length < 2)}
      {next && next !== source && option("Move to next group", () => place(menu.id, { group: next.group.id, zone: "center" }))}
      {panes.length > 1 && option("Unsplit all", () => setLayout({ id: "root", tabs: order, selected: active }))}
      {canDetach(menu.id) && destinations(roster).map(w => option("Move to " + w.label, () => void detach(menu.id, w.destination), byId.get(menu.id)?.busy))}
      {panelIds.has(menu.id) && option("Close tab", () => byId.get(menu.id)?.onClose?.(), byId.get(menu.id)?.busy)}
    </div>}
  </div>;
}
