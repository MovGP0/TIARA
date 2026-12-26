import { useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import type { MenuItem } from "./MenuBar";

interface Props
{
  id: string;
  label: string;
  items: MenuItem[];
  anchor: HTMLElement | null;
  nested: boolean;
  autoFocus: boolean;
  onKeyDown: (event: KeyboardEvent) => void;
  register: (index: number, node: HTMLButtonElement | null) => void;
  expanded: (index: number) => boolean;
  controls: (index: number) => string;
  onHover: (index: number) => void;
  onActivate: (index: number) => void;
}

export function MenuPopup({ id, label, items, anchor, nested, autoFocus, onKeyDown, register, expanded, controls, onHover, onActivate }: Props)
{
  const ref = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState({ left: 8, top: 8 });
  useLayoutEffect(() =>
  {
    if (autoFocus)
    {
      const enabled = ref.current?.querySelector<HTMLButtonElement>(":scope > button:not(:disabled)");
      (enabled ?? ref.current)?.focus();
    }
  }, [autoFocus]);
  useLayoutEffect(() =>
  {
    const place = () =>
    {
      if (!anchor || !ref.current) { return; }
      const button = anchor.getBoundingClientRect();
      const popup = ref.current.getBoundingClientRect();
      const footer = !nested && !!anchor.closest("dialog footer");
      let left = nested ? button.right - 3 : footer ? button.right - popup.width : button.left;
      if (nested && left + popup.width > window.innerWidth - 8) { left = button.left - popup.width + 3; }
      left = Math.max(8, Math.min(left, window.innerWidth - popup.width - 8));
      const preferredTop = footer ? button.top - 5 - popup.height : nested ? button.top - 5 : button.bottom + 5;
      const top = Math.max(8, Math.min(preferredTop, window.innerHeight - popup.height - 8));
      setPosition({ left, top });
    };
    place();
    window.addEventListener("resize", place);
    window.addEventListener("scroll", place, true);
    return () => { window.removeEventListener("resize", place); window.removeEventListener("scroll", place, true); };
  }, [anchor, nested, items]);
  return <div ref={ref} id={id} className="menu-popup" role="menu" tabIndex={-1} aria-label={label}
    style={position} onKeyDown={onKeyDown}>
    {items.map((item, index) => item.separator ? <div key={item.id ?? index} role="separator" className="menu-separator" /> :
      <button type="button" key={item.id ?? item.label} ref={(node) => register(index, node)} data-command-id={item.id}
        role={item.checked === undefined ? "menuitem" : "menuitemcheckbox"} aria-checked={item.checked}
        disabled={item.disabled} title={item.reason} aria-description={item.reason} tabIndex={-1}
        aria-haspopup={item.children?.length ? "menu" : undefined}
        aria-expanded={item.children?.length ? expanded(index) : undefined}
        aria-controls={item.children?.length && expanded(index) ? controls(index) : undefined}
        className={expanded(index) ? "active" : ""} onPointerEnter={() => onHover(index)} onClick={() => onActivate(index)}>
        <span className="menu-check" aria-hidden="true">{item.checked ? "✓" : ""}</span>
        <span className="menu-caption">{item.label}</span><kbd>{item.shortcut}</kbd>
        <span className="menu-arrow" aria-hidden="true">{item.children?.length ? "›" : ""}</span>
      </button>)}
  </div>;
}
