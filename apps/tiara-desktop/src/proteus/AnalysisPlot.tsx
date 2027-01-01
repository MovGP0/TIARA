import { Rsx } from "../instruments/Rsx";
import { useLayoutEffect, useRef, useState } from "react";

export const left = 78;
const right = 68;

export function usePlotSize()
{
  const panel = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState(816);
  useLayoutEffect(() =>
  {
    const node = panel.current;
    if (!node) { return; }
    const measure = () => setSize(Math.max(340, node.clientWidth));
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    measure();
    return () => observer.disconnect();
  }, []);
  const width = size - left - right;
  return { panel, width, size };
}

export function Trace(props:
  { width: number; values: (number | null)[]; cursor: number; top: number; label: string; phase?: boolean; positions?: number[]; unit?: string; secondary?: boolean })
{
  return <Rsx svg view="ProteusTrace" snapshot={props} />;
}
