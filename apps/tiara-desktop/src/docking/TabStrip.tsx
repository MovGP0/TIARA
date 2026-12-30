import { useEffect, useRef } from "react";
import type { PointerEvent, ReactNode, RefObject } from "react";
import { Icon } from "../Icon";
import { desktop } from "./ipc";
import { zoneAt, type Target } from "./layout";

export interface Tab {
  id: string; name: string; modified: boolean;
  icon?: ReactNode; onClose?: () => void; busy?: boolean;
}
export interface Preview { id: string; x: number; y: number; target?: Target; outside: boolean }
export interface Popup { id: string; x: number; y: number }

function destination(space: HTMLElement, x: number, y: number): Target | undefined {
  const element = document.elementFromPoint(x, y);
  if (!element || !space.contains(element)) { return; }
  const pane = element.closest<HTMLElement>("[data-dock-group]");
  const group = pane?.dataset.dockGroup;
  if (!pane || !group) { return; }
  if (element.closest(".dock-strip")) {
    const before = [...pane.querySelectorAll<HTMLElement>("[data-dock-tab]")].find(tab => {
      const rect = tab.getBoundingClientRect();
      return x < rect.left + rect.width / 2;
    });
    return { group, zone: "center", before: before?.dataset.dockTab };
  }
  const rect = pane.getBoundingClientRect();
  return { group, zone: zoneAt((x - rect.left) / rect.width, (y - rect.top) / rect.height) };
}

interface Props {
  tabs: Tab[]; selected: string; primary: boolean; disabled: boolean;
  onSelect: (id: string) => void; closePython: () => void;
  space: RefObject<HTMLElement | null>; preview: (drag?: Preview) => void;
  drop: (drag: Preview) => void; menu: (state: Popup) => void;
  children?: ReactNode;
}

export function TabStrip({ tabs, selected, primary, disabled, onSelect, closePython, space, preview, drop, menu, children }: Props) {
  const strip = useRef<HTMLDivElement>(null);
  const started = useRef<{ id: string; x: number; y: number; pointer: number; moved: boolean } | null>(null);
  const ignoreClick = useRef(false);
  useEffect(() => {
    strip.current?.querySelector(".active")?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [selected, tabs.length]);
  useEffect(() => {
    function cancel(event: KeyboardEvent) {
      if (event.key !== "Escape" || !started.current) { return; }
      event.preventDefault(); event.stopPropagation();
      ignoreClick.current = true;
      started.current = null; preview();
    }
    window.addEventListener("keydown", cancel, true);
    return () => window.removeEventListener("keydown", cancel, true);
  }, [preview]);

  function drag(event: PointerEvent, finish: boolean) {
    const start = started.current;
    if (!start || event.pointerId !== start.pointer || !space.current) { return; }
    if (finish) { started.current = null; }
    const { clientX: x, clientY: y } = event;
    if (!start.moved && Math.hypot(x - start.x, y - start.y) < 6) { return; }
    start.moved = true;
    ignoreClick.current = true;
    const outside = desktop && (x < 0 || y < 0 || x >= window.innerWidth || y >= window.innerHeight);
    const target = destination(space.current, x, y);
    const state = { id: start.id, x, y, outside, target };
    if (finish) { preview(); drop(state); }
    else { preview(state); }
  }
  return <div className="dock-strip">
    <div ref={strip} className="editor-tabs" role="tablist" aria-label={primary ? "Open circuits" : "Split editors"}
      onWheel={e => { if (!e.deltaX) { e.currentTarget.scrollLeft += e.deltaY; } }}
      onPointerMove={e => drag(e, false)} onPointerUp={e => drag(e, true)}
      onLostPointerCapture={() => { if (started.current) { started.current = null; preview(); } }}>
      {tabs.map(({ id, name, modified, icon, onClose, busy }) => <div key={id} className="dock-tab" data-dock-tab={id}>
        <button type="button" className={"editor-tab" + (selected === id ? " active" : "") + (id === "python" ? " py-tab" : "")}
          role="tab" title={name} aria-selected={selected === id} aria-haspopup="menu" disabled={disabled}
          aria-controls={id === "python" ? "python-editor" : onClose ? id + "-editor" : undefined}
          onClick={event => {
            if (event.detail === 0 || !ignoreClick.current) { onSelect(id); }
            ignoreClick.current = false;
          }}
          onPointerDown={event => {
            if (event.button !== 0 || !event.isPrimary) { return; }
            ignoreClick.current = false;
            started.current = { id, x: event.clientX, y: event.clientY, pointer: event.pointerId, moved: false };
            event.currentTarget.setPointerCapture(event.pointerId);
          }}
          onContextMenu={event => {
            event.preventDefault();
            menu({ id, x: event.clientX, y: event.clientY });
          }}
          onKeyDown={event => {
            if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10")) {
              const box = event.currentTarget.getBoundingClientRect();
              event.preventDefault(); event.stopPropagation(); menu({ id, x: box.left, y: box.bottom }); return;
            }
            const n = tabs.findIndex(t => t.id === id);
            const next = ({ Home: 0, End: tabs.length - 1, ArrowLeft: n - 1, ArrowRight: n + 1 } as Record<string, number>)[event.key];
            if (next === undefined) { return; }
            event.preventDefault(); event.stopPropagation();
            strip.current?.querySelectorAll<HTMLButtonElement>(".editor-tab")[(next + tabs.length) % tabs.length]?.focus();
          }}>
          {icon ?? (id === "python" ? <b aria-hidden="true">&lt;/&gt;</b> : <Icon name="circuit" />)}
          <span>{name}</span>{modified && <span className="dirty-dot" aria-label="Unsaved changes" />}
        </button>
        {id === "python" && <button className="py-close" type="button" aria-label="Close Python Shell"
          title="Close Python Shell (Ctrl+W)" onClick={closePython}>×</button>}
        {onClose && <button className="dock-close" type="button" aria-label={"Close " + name}
          title={"Close " + name + " (Ctrl+W)"} disabled={disabled || busy} onClick={onClose}>×</button>}
      </div>)}
      {children}
    </div>
    <button className="dock-options" aria-label="Tab actions" title="Tab actions (Shift+F10)" aria-haspopup="menu"
      disabled={disabled} onClick={e => {
        const rect = e.currentTarget.getBoundingClientRect();
        menu({ id: selected, x: rect.right - 220, y: rect.bottom });
      }}>⋯</button>
  </div>;
}
