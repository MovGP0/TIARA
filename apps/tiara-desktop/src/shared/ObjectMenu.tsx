import { useLayoutEffect, useRef } from "react";

export interface ObjectMenuPosition
{
  source: SVGElement;
  x: number;
  y: number;
}

export function ObjectMenu({ position, label, actions, onClose }: {
  position: ObjectMenuPosition;
  label: string;
  actions: readonly { label: string; run: () => void }[];
  onClose: () => void;
})
{
  const first = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => { first.current?.focus(); }, [position]);
  function choose(action: () => void)
  {
    position.source.focus();
    onClose();
    action();
  }
  return <div className="menu-popup object-menu" role="menu" aria-label={label}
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
        const elements = [...event.currentTarget.querySelectorAll("button")];
        const selected = elements.indexOf(document.activeElement as HTMLButtonElement);
        elements[(selected + (event.key === "ArrowDown" ? 1 : -1) + elements.length) % elements.length]?.focus();
      }
    }}>
    {actions.map((action, index) => <button key={action.label} type="button" ref={index === 0 ? first : undefined} role="menuitem"
      onClick={() => choose(action.run)}>{action.label}</button>)}
  </div>;
}
