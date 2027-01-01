import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import * as runtime from "../wasm.ts";

type Slot = { node: HTMLElement | SVGElement; name: string; key: number };
type View = { update(snapshot: string): void; free(): void };
type Constructor = new (root: Element, snapshot: string, send: (json: string) => void) => View;
type Module = typeof runtime;
type Name = { [K in keyof Module]: Module[K] extends Constructor ? K : never }[keyof Module];
type Props<C, S = unknown> = { svg?: boolean; view: Name; snapshot: S; send?: (command: C) => void; slots?: Record<string, ReactNode> };

export function Rsx<C>({ view, snapshot, send, slots, svg }: Props<C>) {
  return <Mount key={svg ? "svg-" + view : view} svg={svg} view={view} create={runtime[view]}
    snapshot={JSON.stringify(snapshot)} slots={slots} send={json => send?.(JSON.parse(json))} />;
}

// React owns the host and the children of named slots. Dioxus owns everything between.
function Mount({ create, snapshot, send, slots, svg }: Props<string, string> & { create: Constructor }) {
  const root = useRef<HTMLDivElement | SVGGElement>(null);
  const mounted = useRef<View | null>(null);
  const handler = useRef(send);
  const [targets, setTargets] = useState<Slot[]>([]);
  useLayoutEffect(() => { handler.current = send; });
  useLayoutEffect(() => {
    if (mounted.current) { mounted.current.update(snapshot); }
    else { mounted.current = new create(root.current!, snapshot, value => handler.current?.(value)); }
  }, [create, snapshot]);
  useLayoutEffect(() => {
    const element = root.current!;
    return () => {
      mounted.current?.free();
      mounted.current = null;
      element.replaceChildren();
    };
  }, []);
  const hasSlots = !!slots;
  useLayoutEffect(() => {
    if (!hasSlots) { return; }
    const host = root.current!;
    let previous: Slot[] = [];
    let nextKey = 0;
    // A row icon can occur many times. Keep the portal tied to its DOM node
    // across reordering, and remount it if the slot starts showing another view.
    const identities = new WeakMap<Element, Slot>();
    function identify(node: HTMLElement | SVGElement): Slot {
      const name = node.dataset.rsxSlot!;
      const current = identities.get(node);
      if (current?.name === name) { return current; }
      const slot = { node, name, key: nextKey++ };
      identities.set(node, slot);
      return slot;
    }
    // Each virtual DOM numbers its own nodes. A nested root's event must not
    // be interpreted a second time using the outer root's element IDs.
    const events = ["click", "dblclick", "input", "change", "submit", "keydown", "keyup", "pointerdown",
      "pointerup", "pointermove", "pointercancel", "mousedown", "mouseup", "focusin", "focusout", "wheel"];
    function isolate(event: Event) {
      if (event.target instanceof Element && event.target.closest(".rsx-root") !== host) {
        event.stopPropagation();
      }
    }
    function detach() {
      for (const { node: slot } of previous) {
        for (const name of events) { slot.removeEventListener(name, isolate); }
      }
    }
    function sync() {
      const next = [...host.querySelectorAll<HTMLElement | SVGElement>("[data-rsx-slot]")]
        .filter(el => el.closest(".rsx-root") === host).map(identify);
      if (next.length !== previous.length || next.some((el, i) => el !== previous[i])) {
        detach();
        for (const { node: slot } of next) {
          for (const name of events) { slot.addEventListener(name, isolate); }
        }
        previous = next;
        setTargets(next);
      }
    }
    const observer = new MutationObserver(sync);
    observer.observe(host, { childList: true, subtree: true, attributes: true, attributeFilter: ["data-rsx-slot"] });
    sync();
    return () => { observer.disconnect(); detach(); };
  }, [hasSlots]);
  const attach = (node: HTMLDivElement | SVGGElement | null) => { root.current = node; };
  return <>{svg ? <g className="rsx-root" ref={attach} /> : <div className="rsx-root" ref={attach} />}
    {slots && targets.map(({ name, node, key }) => createPortal(slots[name], node, key))}
  </>;
}
