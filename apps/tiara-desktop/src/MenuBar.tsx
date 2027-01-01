import { useEffect, useId, useRef, useState } from "react";
import { Rsx } from "./instruments/Rsx";
import { nearestMenuScope, ownsMenuAccelerator } from "./menuScope";

const menuWindowSelector = 'dialog,[role="dialog"]';

function menuWindow(element: Element | null): Element | null
{
  return nearestMenuScope(element?.closest(menuWindowSelector) ?? null,
    (scope) => scope.parentElement?.closest(menuWindowSelector) ?? null,
    (scope) => [...scope.querySelectorAll('[role="menubar"]')].some((menu) => menu.closest(menuWindowSelector) === scope));
}

export interface MenuItem
{
  id?: string;
  label: string;
  shortcut?: string;
  accelerator?: number;
  separator?: boolean;
  disabled?: boolean;
  reason?: string;
  checked?: boolean;
  children?: MenuItem[];
  run?: () => void;
}
export interface Menu { id?: string; label: string; accelerator?: number; items: MenuItem[] }

export function MenuBar({ menus, label = "Main menu", onShortcut }: {
  menus: Menu[];
  label?: string;
  onShortcut?: (event: KeyboardEvent) => void;
})
{
  const bar = useRef<HTMLDivElement>(null);
  // Nested Dioxus slots isolate native events before they reach window.
  // Forward unhandled shortcuts after the menu has processed navigation.
  useEffect(() => {
    const host = bar.current;
    if (!host || !onShortcut) return;
    function forward(event: KeyboardEvent) {
      if (event.defaultPrevented) return;
      event.stopPropagation();
      onShortcut?.(event);
    }
    host.addEventListener("keydown", forward);
    return () => host.removeEventListener("keydown", forward);
  }, [onShortcut]);
  const prefix = useId().replaceAll(":", "");
  const [request, setRequest] = useState<{ revision: number; root?: number }>();
  function navigate(root?: number) {
    setRequest(previous => ({ revision: (previous?.revision ?? 0) + 1, root }));
  }
  useEffect(() => {
    const expanded = () => bar.current?.querySelector('[role="menu"]');
    function outside(event: globalThis.PointerEvent)
    {
      if (!expanded() || bar.current?.contains(event.target as Node)) { return; }
      event.preventDefault(); event.stopImmediatePropagation();
      const consumeClick = (click: MouseEvent) => { click.preventDefault(); click.stopImmediatePropagation(); };
      document.addEventListener("click", consumeClick, { capture: true, once: true });
      document.addEventListener("pointerup", () =>
      {
        setTimeout(() => document.removeEventListener("click", consumeClick, true), 0);
      }, { capture: true, once: true });
      navigate();
    }
    function focusOutside(event: FocusEvent)
    {
      if (expanded() && !bar.current?.contains(event.target as Node)) { navigate(); }
    }
    document.addEventListener("pointerdown", outside, true);
    document.addEventListener("focusin", focusOutside);
    return () =>
    {
      document.removeEventListener("pointerdown", outside, true);
      document.removeEventListener("focusin", focusOutside);
    };
  }, []);
  useEffect(() =>
  {
    const accelerator = (event: globalThis.KeyboardEvent) =>
    {
      if (!event.altKey || event.ctrlKey || event.metaKey || event.key.length !== 1)
      {
        return;
      }
      const current = bar.current;
      if (!current)
      {
        return;
      }
      const modal = [...document.querySelectorAll("dialog[open]")].at(-1);
      if (!ownsMenuAccelerator({ owner: menuWindow(current), focused: menuWindow(document.activeElement),
        modalActive: !!modal, insideModal: !!modal?.contains(current) }))
      {
        return;
      }
      const index = menus.findIndex((menu) => menu.accelerator !== undefined &&
        menu.label[menu.accelerator]?.toLowerCase() === event.key.toLowerCase());
      if (index < 0) { return; }
      event.preventDefault(); event.stopImmediatePropagation(); navigate(index);
    };
    window.addEventListener("keydown", accelerator, true);
    return () => window.removeEventListener("keydown", accelerator, true);
  });
  function invoke({ path }: { path: number[] }) {
    let items = menus[path[0]]?.items;
    for (const index of path.slice(1)) {
      const row = items?.[index];
      if (!row || row.disabled || row.separator) return;
      if (!row.children?.length) { row.run?.(); return; }
      items = row.children;
    }
  }
  return <div ref={bar} className="menu-host">
    <Rsx view="MenuSurface" snapshot={{ menus, label, prefix, request }} send={invoke} />
  </div>;
}
