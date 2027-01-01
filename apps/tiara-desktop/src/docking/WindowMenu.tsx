import { useLayoutEffect, useRef, useState } from "react";
import type { WindowDestination, WindowLayout } from "./toolBus";

type Destinations = { id: string; label: string; destination: WindowDestination }[];
export const mainWindow: Destinations = [{ id: "main", label: "main window", destination: { kind: "main" } }];

export function targetWindow(destination: WindowDestination, prefix: "editor" | "instrument") {
  switch (destination.kind) {
    case "main": return undefined;
    case "new": return prefix + "-" + crypto.randomUUID().replaceAll("-", "");
    case "window": return destination.id;
  }
}

export function destinations(windows: WindowLayout["windows"], current = "main"): Destinations {
  const targets: Destinations = [
    { id: "new", label: "new window", destination: { kind: "new" } },
    ...mainWindow,
    ...windows.map(w => ({ ...w, destination: { kind: "window" as const, id: w.id } })),
  ];
  return targets.filter(target => target.id !== current);
}

/** A detached window has one menu for its selected tab, including single-tab views. */
export function WindowMenu({ targets, move, disabled }: {
  targets: Destinations; move: (destination: WindowDestination) => void; disabled?: boolean;
}) {
  const button = useRef<HTMLButtonElement>(null);
  const popup = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  useLayoutEffect(() => {
    const menu = popup.current;
    if (!open || !menu || !button.current) { return; }
    const rect = button.current.getBoundingClientRect();
    menu.style.top = rect.bottom + "px";
    menu.style.right = Math.max(4, window.innerWidth - rect.right) + "px";
    menu.querySelector("button")?.focus();
    function close() { setOpen(false); }
    function outside(event: PointerEvent) {
      if (!menu?.contains(event.target as Node) && !button.current?.contains(event.target as Node)) { close(); }
    }
    window.addEventListener("pointerdown", outside, true);
    window.addEventListener("blur", close);
    window.addEventListener("resize", close);
    return () => {
      window.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("blur", close);
      window.removeEventListener("resize", close);
    };
  }, [open]);
  function dismiss() { setOpen(false); button.current?.focus(); }
  return <>
    <button ref={button} className="dock-options" type="button" aria-label="Tab actions" title="Tab actions"
      aria-haspopup="menu" aria-expanded={open} disabled={disabled} onClick={() => setOpen(!open)}>⋯</button>
    {open && <div ref={popup} role="menu" className="dock-menu" aria-label="Tab actions" onKeyDown={event => {
      event.stopPropagation();
      if (event.key === "Escape" || event.key === "Tab") { event.preventDefault(); dismiss(); return; }
      const items = [...event.currentTarget.querySelectorAll("button")];
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        const index = items.indexOf(event.target as HTMLButtonElement);
        items[(index + (event.key === "ArrowDown" ? 1 : -1) + items.length) % items.length].focus();
      }
    }}>
      {targets.map(target => <button key={target.id} role="menuitem" type="button"
        onClick={() => { dismiss(); move(target.destination); }}>Move to {target.label}</button>)}
    </div>}
  </>;
}
