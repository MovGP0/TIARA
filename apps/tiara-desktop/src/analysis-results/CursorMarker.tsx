import { useState } from "react";
import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { ObjectMenu } from "../shared/ObjectMenu";
import type { ObjectMenuPosition } from "../shared/ObjectMenu";
import type { Extremum, Scope } from "./cursorExtrema";
import type { Cursor } from "./resultPlot";

/** A menu belongs to the displayed marker, so switching diagrams or
 * removing the marker also drops the pending command. */
export function CursorMarker({ kind, x, top, bottom, className, position, jump, annotate, remove, children }: {
  kind: "a" | "b"; x: number; top: number; bottom: number; className?: string;
  position?: Cursor; jump?: (scope: Scope, target: Extremum) => void;
  annotate?: () => void; remove?: () => void; children: ReactNode;
})
{
  const [menu, setMenu] = useState<(ObjectMenuPosition & { position?: Cursor; submenu?: boolean })>();
  const host = menu && position === menu.position && menu.source.closest(".results-window");
  const name = kind.toUpperCase();
  function erase(source: SVGElement | HTMLElement)
  {
    source.closest("svg")?.focus();
    remove?.();
  }
  return <>
    <g className={className} data-result-cursor={name} role={remove && "group"}
      aria-label={remove && `Cursor ${name} marker`} tabIndex={remove ? 0 : undefined}
      aria-keyshortcuts={remove && "Delete Shift+F10"}
      onContextMenu={event =>
      {
        if (!remove) { return; }
        event.preventDefault(); event.stopPropagation();
        setMenu({ source: event.currentTarget, x: event.clientX, y: event.clientY, position });
      }}
      onKeyDown={event =>
      {
        if (!remove) { return; }
        if (event.key === "Delete") { erase(event.currentTarget); }
        else if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10"))
        {
          const { right, top } = event.currentTarget.getBoundingClientRect();
          setMenu({ source: event.currentTarget, x: right, y: top, position });
        }
        else { return; }
        event.preventDefault(); event.stopPropagation();
      }}>
      {children}
      {remove && <rect x={x - 6} y={top} width={12} height={bottom - top} fill="transparent" stroke="none" cursor="context-menu" />}
    </g>
    {host && menu && remove && createPortal(
      <div onPointerDown={event => event.stopPropagation()} onKeyDown={event =>
      {
        event.stopPropagation();
        if (menu.submenu && event.key === "ArrowLeft")
        {
          event.preventDefault();
          setMenu({ ...menu, submenu: false });
        }
      }}>
        <ObjectMenu label={menu.submenu ? "Jump to" : `Cursor ${name} actions`} position={menu}
          onClose={() => setMenu(undefined)}
          actions={menu.submenu && jump ? [
            { label: "Global maximum", run: () => jump("global", "maximum") },
            { label: "Global minimum", run: () => jump("global", "minimum") },
            { label: "Local maximum", run: () => jump("local", "maximum") },
            { label: "Local minimum", run: () => jump("local", "minimum") },
          ] : [
            ...(jump ? [{ label: "Jump to", run: () => setMenu({ ...menu, submenu: true }) }] : []),
            ...(annotate ? [{ label: "Annotate curve point...", run: annotate }] : []),
            { label: "Delete", run: () => erase(menu.source) },
          ]} />
      </div>, host)}
  </>;
}
