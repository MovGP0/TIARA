import type { WindowDestination } from "./toolBus";
import { destinations, targetWindow } from "./WindowMenu";
import { DockTab } from "./DockTab";
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type PointerEvent, type ReactNode } from "react";
import { Icon } from "../Icon";
import type { WorkbenchLayout } from "../workbenchLayout";
import { desktop } from "./ipc";
import { WindowHost } from "./ToolWindowHost";
import "./tools.css";

type Tool = string;
type Position = { side: "left" | "right" | "top" | "bottom" | "floating"; x: number; y: number };
const edges = ["left", "right", "top", "bottom", "floating"] as const;
const builtins = ["library", "templates", "groups", "properties", "results"] as const;
const names: Record<string, string> = { library: "Components", properties: "Properties", templates: "Templates", groups: "Groups", results: "Results" };
const defaults: Record<string, Position> = {
  library: { side: "left", x: 60, y: 90 }, properties: { side: "right", x: 650, y: 90 },
  templates: { side: "left", x: 350, y: 95 }, groups: { side: "left", x: 390, y: 120 },
  results: { side: "bottom", x: 240, y: 320 },
};
const key = "tiara.tool-windows.v1";
function read() {
  const positions = { ...defaults };
  try {
    const saved = JSON.parse(localStorage.getItem(key) ?? "null");
    for (const id of builtins) {
      const p = saved?.[id];
      if (p && edges.includes(p.side) && Number.isFinite(p.x) && Number.isFinite(p.y)) { positions[id] = p; }
    }
    const order = builtins.filter(id => saved?.order?.includes(id)).sort((a,b) => saved.order.indexOf(a) - saved.order.indexOf(b));
    return { positions, order: [...new Set<string>([...order, ...builtins])] };
  } catch { return { positions, order: [...builtins] as string[] }; }
}

export type ToolRegistration = { id: string; label: string; active: boolean; close: () => void };
export function useToolWindows(layout: WorkbenchLayout, change: (change: Partial<WorkbenchLayout>) => void,
  exam: boolean, extra: ToolRegistration[], focus: object | undefined, report: (reason: string) => void) {
  const [{ positions, order }, update] = useState(read);
  const [windows, setWindows] = useState<Record<string, string>>({});
  const returned = useCallback((id: string) => setWindows(prev =>
    Object.fromEntries(Object.entries(prev).filter(([, target]) => target !== id))), []);
  const entries: ToolRegistration[] = builtins.filter(id => layout[id] && !(exam && id === "properties"))
    .map(id => ({ id, label: names[id], active: true, close: () => change({ [id]: false }) }));
  entries.push(...extra);
  const ids = entries.map(t => t.id);
  const labels: Record<string, string> = { ...names, ...Object.fromEntries(entries.map(t => [t.id, t.label])) };
  const actual = exam ? defaults : positions;
  function location(id: string) { return actual[id] ?? defaults.results; }
  function show(id: string) {
    update(prev => prev.order[0] === id ? prev : { ...prev, order: [id, ...prev.order.filter(t => t !== id)] });
  }
  useLayoutEffect(() => {
    const latest = extra.filter(t => t.active).at(-1);
    if (latest) { show(latest.id); }
  }, [focus]);
  useLayoutEffect(() => {
    const live = new Set([...ids, ...builtins]);
    update(prev => prev.order.every(id => live.has(id)) ? prev : {
      positions: Object.fromEntries(Object.entries(prev.positions).filter(([id]) => live.has(id))),
      order: prev.order.filter(id => live.has(id)),
    });
    setWindows(prev => Object.keys(prev).every(id => ids.includes(id)) ? prev :
      Object.fromEntries(Object.entries(prev).filter(([id]) => ids.includes(id))));
  }, [JSON.stringify(ids)]);
  useEffect(() => {
    const saved = Object.fromEntries(builtins.map(id => [id, positions[id]]));
    try { localStorage.setItem(key, JSON.stringify({ ...saved, order: order.filter(id => names[id]) })); } catch { /* session only */ }
  }, [positions, order]);
  const roster = [...new Set(Object.values(windows))].map((id, i) => ({ id, label: "Window " + (i + 1) }));
  function transfer(id: string, destination: WindowDestination) {
    const target = targetWindow(destination, "instrument");
    setWindows(prev => {
      const next = { ...prev };
      if (target === undefined) { delete next[id]; } else { next[id] = target; }
      return next;
    });
    show(id);
  }
  function tool(id: string) {
    const position = location(id);
    const tabs = entries.filter(t => t.active && !windows[t.id] &&
      (t.id === id || (position.side !== "floating" && location(t.id).side === position.side))).map(t => t.id);
    const visible = (order.find(t => tabs.includes(t)) ?? tabs[0]) === id;
    return {
      id, position, visible, tabs, grouped: tabs.length > 1, show, exam, labels, roster, transfer,
      close: () => entries.find(t => t.id === id)?.close(),
      reset: () => { update({ positions: defaults, order: [...builtins] }); setWindows({}); change({ library: true, templates: false, groups: false, properties: true }); },
      move: (which: Tool, destination: Position) => {
        if (!exam) { show(which); update(prev => ({ ...prev, positions: { ...prev.positions, [which]: destination } })); }
      },
    };
  }
  const occupied = (side: Position["side"]) => entries.some(t => t.active && !windows[t.id] && location(t.id).side === side);
  const hosts = roster.map(({id}) => {
    const members = entries.filter(t => windows[t.id] === id);
    const selected = order.map(key => members.find(t => t.id === key)).find(Boolean) ?? members[0];
    if (!selected) { return null; }
    const tabs = members.map(t => ({ session: t.id, label: t.label }));
    return <WindowHost key={id} id={id} layout={{ session: selected.id, tabs, windows: roster }}
      current={selected.active} move={transfer} select={show} returned={returned} report={report} />;
  });
  return { tool, hosts, library: tool("library"), properties: tool("properties"), templates: tool("templates"),
    groups: tool("groups"), results: tool("results"), show, left: occupied("left"), right: occupied("right") || exam,
    top: occupied("top"), bottom: occupied("bottom") };
}
export type ToolDock = ReturnType<typeof useToolWindows>["library"];

function clamp(value: number, limit: number) { return Math.max(0, Math.min(value, limit)); }

export function ToolPanel({ dock, children, actions }: { dock: ToolDock; children: ReactNode; actions?: ReactNode }) {
  const { id, position, visible, exam, labels: names } = dock;
  const instrument = !builtins.some(key => key === id);
  const panel = useRef<HTMLElement>(null);
  const popup = useRef<HTMLDivElement>(null);
  const [menu, setMenu] = useState<{ x: number; y: number; tool: Tool }>();
  const [hint, setHint] = useState<Position>();
  const origin = useRef<{ id: Tool; x: number; y: number; moved: boolean } | null>(null);
  const floating = position.side === "floating";
  useLayoutEffect(() => {
    const node = panel.current!;
    if (!floating || !visible) { return; }
    const fit = () => {
      node.style.left = clamp(position.x, window.innerWidth - node.offsetWidth) + "px";
      node.style.top = clamp(position.y, window.innerHeight - node.offsetHeight) + "px";
    };
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(node);
    window.addEventListener("resize", fit);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", fit);
      node.style.removeProperty("left"); node.style.removeProperty("top");
    };
  }, [position, floating, visible]);
  useLayoutEffect(() => {
    if (!visible || !menu) { setMenu(undefined); return; }
    const node = popup.current!;
    node.style.left = clamp(menu.x, window.innerWidth - node.offsetWidth) + "px";
    node.style.top = clamp(menu.y, window.innerHeight - node.offsetHeight) + "px";
    node.querySelector("button")?.focus();
    const close = (e: Event) => { if (!node.contains(e.target as Node)) { setMenu(undefined); } };
    window.addEventListener("pointerdown", close, true);
    window.addEventListener("blur", close);
    return () => { window.removeEventListener("pointerdown", close, true); window.removeEventListener("blur", close); };
  }, [visible, menu]);
  function drop(e: PointerEvent<HTMLButtonElement>, finish: boolean) {
    const start = origin.current;
    if (!start || !e.currentTarget.hasPointerCapture(e.pointerId)) { return; }
    if (!start.moved && Math.hypot(e.clientX - start.x, e.clientY - start.y) < 6) { return; }
    start.moved = true;
    const rect = panel.current!.closest(".panel-grid")!.getBoundingClientRect();
    const x = e.clientX;
    const edge = Math.min(205, rect.width * 0.21);
    const placement: Position = { side: x < rect.left + edge ? "left" : x > rect.right - edge ? "right" :
      e.clientY < rect.top + rect.height * .2 ? "top" : e.clientY > rect.bottom - rect.height * .2 ? "bottom" : "floating",
      x: clamp(x - 80, window.innerWidth - 260), y: clamp(e.clientY - 18, window.innerHeight - 300) };
    if (finish) { setHint(undefined); dock.move(start.id, placement); }
    else { setHint(placement); }
  }
  const tabs = dock.tabs;
  return <aside ref={panel} className={(instrument ? "instrument-tabs" : id) + " island tool-panel"} hidden={!visible} data-side={position.side}
    aria-label={id === "library" ? "Component library panel" : names[id] + " panel"}>
    <div className="panel-heading tool-heading">
      <div role="tablist" aria-label={instrument ? "Measurement devices" : "Tool tabs"}>
        {tabs.map(tool => <DockTab kind="tool" key={tool} id={visible ? "tab-" + tool : undefined} aria-selected={tool === id} title={names[tool]} aria-label={names[tool]}
          onClick={e => { if (!e.detail || !origin.current?.moved) { dock.show(tool); } }}
          onPointerDown={e => {
            if (exam || e.button !== 0 || !e.isPrimary) { return; }
            origin.current = { id: tool, x: e.clientX, y: e.clientY, moved: false };
            e.currentTarget.setPointerCapture(e.pointerId);
          }}
          onPointerMove={e => drop(e, false)} onPointerUp={e => drop(e, true)} onLostPointerCapture={() => setHint(undefined)}
          onKeyDown={e => { if (desktop && !exam && e.shiftKey && e.key === "F4") { e.preventDefault(); dock.transfer(tool, { kind: "new" }); } }}
          menu={exam ? undefined : (x,y) => setMenu({x,y,tool})}>{tool === id || !builtins.some(key => key === tool) ? <span>{names[tool]}</span> : <Icon name={tool as typeof builtins[number]} />}</DockTab>)}
      </div>
      {actions}
      {desktop && !exam && <button type="button" aria-label={instrument ? "Detach" : "Detach " + names[id]}
        title="Move to new window" onClick={() => dock.transfer(id, { kind: "new" })}>↗</button>}
      {!exam && <button type="button" aria-label={"Move " + names[id]} aria-haspopup="menu" title={"Move " + names[id]}
        onClick={e => {
          const r = e.currentTarget.getBoundingClientRect();
          setMenu({ x: r.right - 160, y: r.bottom, tool: id });
        }}>⋯</button>}
      <button type="button" title={"Hide " + names[id]} aria-label={"Hide " + names[id].toLowerCase()}
        onClick={dock.close}><Icon name="close" /></button>
    </div>
    <div className="tool-content" id={"tool-" + id}>{children}</div>
    {menu && <div ref={popup} className="dock-menu" role="menu" aria-label={"Move " + names[menu.tool]}
      onKeyDown={e => {
        e.stopPropagation();
        if (e.key === "Escape" || e.key === "Tab") { e.preventDefault(); setMenu(undefined); panel.current?.querySelector<HTMLElement>("[aria-selected=true]")?.focus(); }
        if (e.key === "ArrowDown" || e.key === "ArrowUp") {
          const items = [...e.currentTarget.querySelectorAll("button")];
          e.preventDefault();
          items[(items.indexOf(e.target as HTMLButtonElement) + items.length + (e.key === "ArrowDown" ? 1 : -1)) % items.length].focus();
        }
      }}>
      {edges.map(side =>
        <button key={side} role="menuitem" type="button" onClick={() => {
          setMenu(undefined);
          dock.move(menu.tool, { ...position, side });
        }}>{side === "floating" ? "Float in workbench" : "Dock " + side}</button>)}
      {desktop && destinations(dock.roster).map(target =>
        <button key={target.id} role="menuitem" onClick={() => { setMenu(undefined); dock.transfer(menu.tool, target.destination); }}>Move to {target.label}</button>)}
      <button role="menuitem" type="button" onClick={() => { setMenu(undefined); dock.reset(); }}>Reset tool layout</button>
    </div>}
    {hint && <div className="tool-hint" data-target={hint.side} style={hint.side === "floating" ? { left: hint.x, top: hint.y } : undefined} />}
  </aside>;
}
