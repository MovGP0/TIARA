import { useRef, useState } from "react";
import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { Rsx } from "../instruments/Rsx";
import { ObjectMenu } from "../shared/ObjectMenu";
import type { ObjectMenuPosition } from "../shared/ObjectMenu";
import type { Extremum, Scope } from "./cursorExtrema";
import type { Cursor } from "./resultPlot";

type CursorCommand = { type: "erase" } | { type: "menu"; point: [number, number] | null };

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
  const root = useRef<SVGGElement>(null);
  function dispatch(command: CursorCommand)
  {
    const source = root.current?.querySelector<SVGGElement>("[data-result-cursor]");
    if (!source || !remove) { return; }
    if (command.type === "erase") { return erase(source); }
    const bounds = source.getBoundingClientRect();
    const [left, y] = command.point ?? [bounds.right, bounds.top];
    setMenu({ source, x: left, y, position });
  }
  return <>
    <g ref={root}>
      <Rsx svg view="CursorMarker" snapshot={{ name, x, top, bottom, className, removable: !!remove }}
        send={dispatch} slots={{ children }} />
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
