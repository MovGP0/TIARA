import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent, PointerEvent } from "react";

type Dock = "floating" | "left" | "right";
type Operation = "move" | "resize";
interface Layout { dock: Dock; width: number; x: number; y: number; floatingWidth: number; floatingHeight: number }
const key = "tiara.component-explorer-layout.v1";
const initial: Layout = { dock: "floating", width: 300, x: 20, y: 90, floatingWidth: 340, floatingHeight: 440 };
const minimum = 240;
const clamp = (value: number, min: number, max: number) => Math.max(0, Math.min(max, Math.max(min, value)));

function readLayout(): Layout
{
  try
  {
    const saved: Partial<Layout> | null = JSON.parse(localStorage.getItem(key) ?? "null");
    if (!saved) { return initial; }
    const result = { ...initial };
    if (saved.dock === "left" || saved.dock === "right") { result.dock = saved.dock; }
    for (const field of ["width", "x", "y", "floatingWidth", "floatingHeight"] as const)
    {
      const value = saved[field];
      if (typeof value === "number" && Number.isFinite(value)) { result[field] = value; }
    }
    return result;
  }
  catch { return initial; }
}

const viewport = () => ({ w: window.innerWidth, h: window.innerHeight });

export function useExplorerLayout()
{
  const [layout, setLayout] = useState(readLayout);
  const [{ w, h }, setViewport] = useState(viewport);
  const [preview, setPreview] = useState<Dock>("floating");
  const drag = useRef<{ pointer: number; op: Operation; startX: number; startY: number; x: number; y: number;
    size: number; height: number; origin: Layout; moved: boolean } | null>(null);
  useEffect(() =>
  {
    const update = () => setViewport(viewport());
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, []);
  useEffect(() =>
  {
    try { localStorage.setItem(key, JSON.stringify(layout)); }
    catch { /* The active view remains usable without local storage. */ }
  }, [layout]);

  // Reserve room for the editor and its rails. Narrow windows temporarily
  // float the panel without replacing the user's preferred dock.
  const maximum = Math.min(520, w - 540);
  const canDock = maximum >= minimum;
  const dock = canDock ? layout.dock : "floating";
  const floating = dock === "floating";
  const width = floating ? clamp(layout.floatingWidth, minimum, w - 12) : clamp(layout.width, minimum, maximum);
  const height = clamp(layout.floatingHeight, 220, h - 12);
  const x = clamp(layout.x, 0, w - width);
  const y = clamp(layout.y, 0, h - height);
  const style = floating ? { left: x, top: y, width, height } : { width };
  function choose(side: Dock) { setLayout(current => ({ ...current, dock: side })); }
  function resize(size: number, tall: number)
  {
    setLayout(current => floating
      ? { ...current, floatingWidth: clamp(size, minimum, w - 12), floatingHeight: clamp(tall, 220, h - 12) }
      : { ...current, width: clamp(size, minimum, maximum) });
  }
  function start(event: PointerEvent<HTMLElement>, op: Operation)
  {
    if (event.button !== 0 || !event.isPrimary || (event.target as Element).closest("button")) { return; }
    event.preventDefault();
    event.currentTarget.focus();
    const box = event.currentTarget.getBoundingClientRect();
    drag.current = { pointer: event.pointerId, op, startX: event.clientX, startY: event.clientY,
      x: event.clientX - box.left, y: event.clientY - box.top, size: width, height, origin: layout, moved: false };
    event.currentTarget.setPointerCapture(event.pointerId);
  }
  function edge(clientX: number): Dock
  {
    if (!canDock) { return "floating"; }
    return clientX <= 30 ? "left" : clientX >= w - 30 ? "right" : "floating";
  }
  function move(event: PointerEvent<HTMLElement>)
  {
    const source = drag.current;
    if (!source || source.pointer !== event.pointerId) { return; }
    const dx = event.clientX - source.startX;
    const dy = event.clientY - source.startY;
    if (source.op === "resize")
    {
      resize(source.size + (dock === "right" ? -dx : dx), source.height + dy);
      return;
    }
    if (!source.moved && Math.abs(dx) + Math.abs(dy) < 5) { return; }
    source.moved = true;
    setPreview(edge(event.clientX));
    setLayout(current => ({ ...current, dock: "floating", x: event.clientX - Math.min(source.x, current.floatingWidth - 16), y: event.clientY - source.y }));
  }
  function finish(event: PointerEvent<HTMLElement>, cancel: boolean)
  {
    const source = drag.current;
    if (!source || source.pointer !== event.pointerId) { return; }
    drag.current = null;
    setPreview("floating");
    if (cancel) { setLayout(source.origin); }
    else if (source.moved) { choose(edge(event.clientX)); }
  }
  function resizeKey(event: KeyboardEvent<HTMLElement>)
  {
    const step = event.shiftKey ? 40 : 10;
    const dx = event.key === "ArrowRight" ? step : event.key === "ArrowLeft" ? -step : 0;
    const dy = floating && event.key === "ArrowDown" ? step : floating && event.key === "ArrowUp" ? -step : 0;
    if (!dx && !dy) { return; }
    event.preventDefault();
    resize(width + (dock === "right" ? -dx : dx), height + dy);
  }
  const pointer = (op: Operation) => ({
    onPointerDown: (event: PointerEvent<HTMLElement>) => start(event, op),
    onPointerMove: move,
    onPointerUp: (event: PointerEvent<HTMLElement>) => finish(event, false),
    onLostPointerCapture: (event: PointerEvent<HTMLElement>) => finish(event, true),
    onPointerCancel: (event: PointerEvent<HTMLElement>) => finish(event, true),
  });
  return { dock, style, canDock, choose, preview, pointer, resizeKey, minimum, maximum: floating ? w - 12 : maximum };
}
