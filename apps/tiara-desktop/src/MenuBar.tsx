import { useEffect, useId, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { MenuPopup } from "./MenuPopup";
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

export function MenuBar({ menus, label = "Main menu" }: { menus: Menu[]; label?: string })
{
  const bar = useRef<HTMLDivElement>(null);
  const prefix = useId().replaceAll(":", "");
  const [open, setOpen] = useState<number[]>([]);
  const [focusPath, setFocusPath] = useState<string | null>(null);
  const roots = useRef<(HTMLButtonElement | null)[]>([]);
  const rows = useRef(new Map<string, HTMLButtonElement>());
  const key = (path: number[]) => path.join("-");
  const popupId = (path: number[]) => `${prefix}-menu-${key(path)}`;
  function itemsAt(path: number[]): MenuItem[]
  {
    let items = menus[path[0]]?.items ?? [];
    for (const index of path.slice(1)) { items = items[index]?.children ?? []; }
    return items;
  }
  function enter(path: number[])
  {
    setFocusPath(key(path)); setOpen(path);
  }
  function closeLevel(path: number[])
  {
    setFocusPath(null); setOpen(path.slice(0, -1));
    if (path.length === 1) { roots.current[path[0]]?.focus(); }
    else { rows.current.get(key(path))?.focus(); }
  }
  function changeRoot(index: number, expand = open.length > 0)
  {
    const next = (index + menus.length) % menus.length;
    setFocusPath(null); setOpen(expand ? [next] : []); roots.current[next]?.focus();
  }
  function activate(item: MenuItem, path: number[])
  {
    if (item.disabled) { return; }
    if (item.children?.length) { enter(path); return; }
    setOpen([]); roots.current[path[0]]?.focus(); item.run?.();
  }
  useEffect(() =>
  {
    if (!open.length) { return; }
    function outside(event: globalThis.PointerEvent)
    {
      if (bar.current?.contains(event.target as Node)) { return; }
      event.preventDefault(); event.stopImmediatePropagation();
      const consumeClick = (click: MouseEvent) => { click.preventDefault(); click.stopImmediatePropagation(); };
      document.addEventListener("click", consumeClick, { capture: true, once: true });
      document.addEventListener("pointerup", () =>
      {
        setTimeout(() => document.removeEventListener("click", consumeClick, true), 0);
      }, { capture: true, once: true });
      setOpen([]);
    }
    function focusOutside(event: FocusEvent)
    {
      if (!bar.current?.contains(event.target as Node)) { setOpen([]); }
    }
    document.addEventListener("pointerdown", outside, true);
    document.addEventListener("focusin", focusOutside);
    return () =>
    {
      document.removeEventListener("pointerdown", outside, true);
      document.removeEventListener("focusin", focusOutside);
    };
  }, [open.length]);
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
      event.preventDefault(); event.stopImmediatePropagation(); enter([index]);
    };
    window.addEventListener("keydown", accelerator, true);
    return () => window.removeEventListener("keydown", accelerator, true);
  });
  function popupKey(event: KeyboardEvent, path: number[])
  {
    const items = itemsAt(path);
    const enabled = items.map((item, index) => ({ item, index })).filter(({ item }) => !item.separator && !item.disabled);
    const active = enabled.findIndex(({ index }) => rows.current.get(key([...path, index])) === document.activeElement);
    const current = enabled[active];
    if (["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key))
    {
      event.preventDefault(); event.stopPropagation();
      if (!enabled.length) { return; }
      const next = event.key === "Home" ? 0 : event.key === "End" ? enabled.length - 1 :
        (active + (event.key === "ArrowDown" ? 1 : -1) + enabled.length) % enabled.length;
      rows.current.get(key([...path, enabled[next].index]))?.focus();
    }
    else if (event.key === "ArrowRight")
    {
      event.preventDefault(); event.stopPropagation();
      if (current?.item.children?.length) { enter([...path, current.index]); }
      else if (path.length === 1) { changeRoot(path[0] + 1); }
    }
    else if (event.key === "ArrowLeft" || event.key === "Escape")
    {
      event.preventDefault(); event.stopPropagation();
      if (path.length > 1 || event.key === "Escape") { closeLevel(path); }
      else { changeRoot(path[0] - 1); }
    }
    else if (!event.ctrlKey && !event.metaKey && event.key.length === 1 && event.key !== " ")
    {
      const matches = enabled.filter(({ item }) => item.accelerator !== undefined &&
        item.label[item.accelerator]?.toLowerCase() === event.key.toLowerCase());
      if (!matches.length) { return; }
      event.preventDefault(); event.stopPropagation();
      const match = matches.find(({ index }) => index > (current?.index ?? -1)) ?? matches[0];
      if (matches.length === 1) { activate(match.item, [...path, match.index]); }
      else { rows.current.get(key([...path, match.index]))?.focus(); }
    }
  }
  return <div ref={bar} className="menu-bar" role="menubar" aria-label={label} onKeyDown={(event) =>
  {
    if (event.key === "Tab") { setOpen([]); }
  }}>
    {menus.map((menu, index) => <div className="menu-root" key={menu.id ?? menu.label}>
      <button type="button" ref={(node) => { roots.current[index] = node; }} role="menuitem" data-command-id={menu.id}
        aria-haspopup="menu" aria-expanded={open[0] === index} aria-controls={open[0] === index ? popupId([index]) : undefined}
        className={open[0] === index ? "active" : ""} onClick={() => { setFocusPath(null); setOpen(open[0] === index ? [] : [index]); }}
        onPointerEnter={() => { if (open.length) { setFocusPath(null); setOpen([index]); roots.current[index]?.focus(); } }} onKeyDown={(event) =>
        {
          if (event.key === "ArrowDown" || event.key === "ArrowUp") { event.preventDefault(); enter([index]); }
          if (event.key === "ArrowLeft" || event.key === "ArrowRight") { event.preventDefault(); changeRoot(index + (event.key === "ArrowLeft" ? -1 : 1)); }
          if (event.key === "Escape") { event.preventDefault(); setOpen([]); }
        }}>{menu.label}</button>
    </div>)}
    {open.map((_, depth) =>
    {
      const path = open.slice(0, depth + 1);
      const anchor = depth === 0 ? roots.current[path[0]] : rows.current.get(key(path));
      const parentItems = depth === 0 ? [] : itemsAt(path.slice(0, -1));
      const label = depth === 0 ? menus[path[0]]?.label : parentItems[path.at(-1)!]?.label;
      return <MenuPopup key={key(path)} id={popupId(path)} label={label ?? "Submenu"} items={itemsAt(path)}
        anchor={anchor ?? null} nested={depth > 0} autoFocus={focusPath === key(path)} onKeyDown={(event) => popupKey(event, path)}
        register={(index, node) => { const id = key([...path, index]); if (node) { rows.current.set(id, node); } else { rows.current.delete(id); } }}
        expanded={(index) => open[depth + 1] === index} controls={(index) => popupId([...path, index])}
        onHover={(index) => { const item = itemsAt(path)[index]; setFocusPath(null); setOpen(item.children?.length && !item.disabled ? [...path, index] : path); }}
        onActivate={(index) => activate(itemsAt(path)[index], [...path, index])} />;
    })}
  </div>;
}
