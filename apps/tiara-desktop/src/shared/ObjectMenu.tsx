import { useLayoutEffect, useRef } from "react";

export interface ObjectMenuPosition
{
  source: SVGElement | HTMLElement;
  x: number;
  y: number;
}

export function ObjectMenu({ position, label, actions, onClose }: {
  position: ObjectMenuPosition;
  label: string;
  actions: readonly { label: string; disabled?: boolean; run: () => void }[];
  onClose: () => void;
})
{
  const menu = useRef<HTMLDivElement>(null);
  useLayoutEffect(() =>
  {
    const target = menu.current?.querySelector<HTMLButtonElement>("button:enabled") ?? menu.current;
    target?.focus();
  }, [position]);
  function choose(action: () => void)
  {
    position.source.focus();
    onClose();
    action();
  }
  return <div ref={menu} tabIndex={-1} className="menu-popup object-menu" role="menu" aria-label={label}
    style={{ left: Math.max(8, Math.min(position.x, window.innerWidth - 180)), top: Math.max(8, Math.min(position.y, window.innerHeight - 32 * actions.length - 16)) }}
    onBlur={(event) => { if (!event.currentTarget.contains(event.relatedTarget)) { onClose(); } }}
    onKeyDown={(event) =>
    {
      if (event.key === "Escape")
      {
        event.preventDefault(); event.stopPropagation(); position.source.focus(); onClose();
      }
      if (event.key === "ArrowDown" || event.key === "ArrowUp")
      {
        event.preventDefault();
        const elements = [...event.currentTarget.querySelectorAll<HTMLButtonElement>("button:enabled")];
        if (!elements.length) { return; }
        const selected = elements.indexOf(document.activeElement as HTMLButtonElement);
        elements[(selected + (event.key === "ArrowDown" ? 1 : -1) + elements.length) % elements.length]?.focus();
      }
    }}>
    {actions.map((action) => <button key={action.label} type="button" disabled={action.disabled} role="menuitem"
      onClick={() => choose(action.run)}>{action.label}</button>)}
  </div>;
}
