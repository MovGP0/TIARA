import { lazy, Suspense, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import "./rsx.css";

type View = { update(snapshot: string): void; free(): void };
type Constructor = new (root: HTMLElement, snapshot: string, send: (json: string) => void) => View;
type Module = typeof import("../../rsx/pkg/tiara_rsx");
type Name = { [K in keyof Module]: Module[K] extends Constructor ? K : never }[keyof Module];
type Props<C, S = unknown> = { view: Name; snapshot: S; send?: (command: C) => void; slots?: Record<string, ReactNode> };

export function Rsx<C>({ view, snapshot, send, slots }: Props<C>) {
  return <Suspense fallback={<span role="status">Connecting…</span>}>
    <Renderer key={view} view={view} snapshot={JSON.stringify(snapshot)} slots={slots}
      send={json => send?.(JSON.parse(json))} />
  </Suspense>;
}

const Renderer = lazy(async () => {
  try {
    const module = await import("../../rsx/pkg/tiara_rsx");
    await module.default();
    return { default: (props: Props<string, string>) => <Mount {...props} create={module[props.view]} /> };
  } catch (reason) {
    return { default: () => <span role="alert">Could not load the instrument display. {String(reason)}</span> };
  }
});

// React owns the host and the children of named slots. Dioxus owns everything between.
function Mount({ create, snapshot, send, slots }: Props<string, string> & { create: Constructor }) {
  const root = useRef<HTMLDivElement>(null);
  const mounted = useRef<View | null>(null);
  const handler = useRef(send);
  const [targets, setTargets] = useState<HTMLElement[]>([]);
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
    let previous: HTMLElement[] = [];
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
      for (const slot of previous) {
        for (const name of events) { slot.removeEventListener(name, isolate); }
      }
    }
    function sync() {
      const next = [...host.querySelectorAll<HTMLElement>("[data-rsx-slot]")]
        .filter(el => el.closest(".rsx-root") === host);
      if (next.length !== previous.length || next.some((el, i) => el !== previous[i])) {
        detach();
        for (const slot of next) {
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
  return <><div className="rsx-root" ref={root} />
    {slots && targets.map(target => {
      const name = target.dataset.rsxSlot!;
      return createPortal(slots[name], target, name);
    })}
  </>;
}
