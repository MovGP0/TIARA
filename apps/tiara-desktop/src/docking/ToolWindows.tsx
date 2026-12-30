import { useEffect, useLayoutEffect, useRef, useState, type PointerEvent, type ReactNode } from "react";
import { Icon } from "../Icon";
import type { WorkbenchLayout } from "../workbenchLayout";
import "./tools.css";

type Tool = "library" | "properties" | "templates" | "groups";
type Side = "left" | "right";
type Position = { side: Side | "floating"; x: number; y: number };
type Arrangement = Record<Tool, Position> & { order: Tool[] };
const names = { library: "Components", properties: "Properties", templates: "Templates", groups: "Groups" };
const all: Tool[] = ["library", "templates", "groups", "properties"];
const defaults: Arrangement = {
  library: { side: "left", x: 60, y: 90 }, properties: { side: "right", x: 650, y: 90 },
  templates: { side: "left", x: 350, y: 95 }, groups: { side: "left", x: 390, y: 120 }, order: all,
};
const key = "tiara.tool-windows.v1";
function read(): Arrangement {
  try {
    const saved = JSON.parse(localStorage.getItem(key) ?? "null");
    if (Array.isArray(saved?.order) && !saved.order.includes("groups")) {
      saved.order.push("groups");
      saved.groups = defaults.groups;
    }
    if (Array.isArray(saved?.order) && saved.order.length === all.length && all.every(t => saved.order.includes(t)) &&
      all.map(t => saved[t]).every(p =>
      p && ["left", "right", "floating"].includes(p.side) && Number.isFinite(p.x) && Number.isFinite(p.y))) {
      return saved;
    }
  } catch { /* Optional preference storage. */ }
  return defaults;
}

export function useToolWindows(layout: WorkbenchLayout, change: (change: Partial<WorkbenchLayout>) => void, exam: boolean) {
  const [positions, setPositions] = useState(read);
  useEffect(() => {
    try { localStorage.setItem(key, JSON.stringify(positions)); } catch { /* Keep this layout for the session. */ }
  }, [positions]);
  // The exam manager reserves the right column temporarily.
  const actual = exam ? defaults : positions;
  function show(tool: Tool) { setPositions(previous => ({ ...previous, order: [tool, ...previous.order.filter(t => t !== tool)] })); }
  function tool(id: Tool) {
    const position = actual[id];
    const tabs = all.filter(t => layout[t] && (!exam || t !== "properties") &&
      (t === id || (position.side !== "floating" && actual[t].side === position.side)));
    const visible = positions.order.find(t => tabs.includes(t)) === id;
    return {
      id, position, visible, tabs, grouped: tabs.length > 1, show, exam,
      close: () => change({ [id]: false }),
      reset: () => { setPositions(defaults); change({ library: true, templates: false, groups: false, properties: true }); },
      move: (which: Tool, destination: Position) => {
        if (!exam) { show(which); setPositions(previous => ({ ...previous, [which]: destination })); }
      },
    };
  }
  const library = tool("library");
  const properties = tool("properties");
  const templates = tool("templates");
  const groups = tool("groups");
  const occupied = (side: Side) => [library, properties, templates, groups].some(t => t.visible && t.position.side === side);
  return { library, properties, templates, groups, show, left: occupied("left"), right: occupied("right") || exam };
}
export type ToolDock = ReturnType<typeof useToolWindows>["library"];

function clamp(value: number, limit: number) { return Math.max(0, Math.min(value, limit)); }

export function ToolPanel({ dock, children, actions }: { dock: ToolDock; children: ReactNode; actions?: ReactNode }) {
  const { id, position, visible, grouped, exam } = dock;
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
    const placement: Position = { side: x < rect.left + edge ? "left" : x > rect.right - edge ? "right" : "floating",
      x: clamp(x - 80, window.innerWidth - 260), y: clamp(e.clientY - 18, window.innerHeight - 300) };
    if (finish) { setHint(undefined); dock.move(start.id, placement); }
    else { setHint(placement); }
  }
  const tabs = dock.tabs;
  return <aside ref={panel} className={id + " island tool-panel"} hidden={!visible} data-side={position.side}
    aria-label={id === "library" ? "Component library panel" : names[id] + " panel"}>
    <div className="panel-heading tool-heading">
      <div role="tablist" aria-label="Tool tabs">
        {tabs.map(tool => <button key={tool} type="button" role="tab" aria-selected={tool === id} title={names[tool]} aria-label={names[tool]}
          onClick={e => { if (!e.detail || !origin.current?.moved) { dock.show(tool); } }}
          onPointerDown={e => {
            if (exam || e.button !== 0 || !e.isPrimary) { return; }
            origin.current = { id: tool, x: e.clientX, y: e.clientY, moved: false };
            e.currentTarget.setPointerCapture(e.pointerId);
          }}
          onPointerMove={e => drop(e, false)} onPointerUp={e => drop(e, true)} onLostPointerCapture={() => setHint(undefined)}
          onContextMenu={e => { e.preventDefault(); if (!exam) { setMenu({ x: e.clientX, y: e.clientY, tool }); } }}
          onKeyDown={e => {
            if (!exam && (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10"))) {
              e.preventDefault(); e.stopPropagation();
              const r = e.currentTarget.getBoundingClientRect();
              setMenu({ tool, x: r.left, y: r.bottom });
            }
            if (grouped && ["ArrowRight", "ArrowLeft"].includes(e.key)) {
              e.preventDefault(); e.stopPropagation();
              const other = tabs[(tabs.indexOf(tool) + tabs.length + (e.key === "ArrowRight" ? 1 : -1)) % tabs.length];
              dock.show(other);
              requestAnimationFrame(() => document.querySelector<HTMLElement>("." + other + " .tool-heading [aria-selected=true]")?.focus());
            }
          }}>{tool === id ? <span>{names[tool]}</span> : <Icon name={tool} />}</button>)}
      </div>
      {actions}
      {!exam && <button type="button" aria-label={"Move " + names[id]} aria-haspopup="menu" title={"Move " + names[id]}
        onClick={e => {
          const r = e.currentTarget.getBoundingClientRect();
          setMenu({ x: r.right - 160, y: r.bottom, tool: id });
        }}>⋯</button>}
      <button type="button" title={"Hide " + names[id]} aria-label={"Hide " + names[id].toLowerCase()}
        onClick={dock.close}><Icon name="close" /></button>
    </div>
    {children}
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
      {(["left", "right", "floating"] as const).map(side =>
        <button key={side} role="menuitem" type="button" onClick={() => {
          setMenu(undefined);
          dock.move(menu.tool, { ...position, side });
        }}>{side === "floating" ? "Float in workbench" : "Dock " + side}</button>)}
      <button role="menuitem" type="button" onClick={() => { setMenu(undefined); dock.reset(); }}>Reset tool layout</button>
    </div>}
    {hint && <div className="tool-hint" data-target={hint.side} style={hint.side === "floating" ? { left: hint.x, top: hint.y } : undefined} />}
  </aside>;
}
