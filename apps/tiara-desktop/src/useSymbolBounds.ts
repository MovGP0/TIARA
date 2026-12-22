import { useCallback, useLayoutEffect, useRef, useState } from "react";
import { GRID } from "./geometry";
import { localBounds, orientedBounds } from "./symbolGeometry";
import type { Bounds, Part, PartSymbol } from "./types";

export type OnSymbolBounds = (part: Part, symbol: PartSymbol | undefined, bounds: Bounds) => void;

export function useSymbolBounds(part: Part, symbol?: PartSymbol, onBounds?: OnSymbolBounds)
{
  const ref = useRef<SVGGElement>(null);
  const [measured, setMeasured] = useState<{ part: Part; symbol?: PartSymbol; bounds: Bounds } | null>(null);
  const measure = useCallback(() =>
  {
    const source = orientedBounds(part, localBounds(part, symbol));
    const box = ref.current?.getBBox();
    if (!box) { return; }
    const bounds = {
      left: Math.min(source.left, box.x / GRID), top: Math.min(source.top, box.y / GRID),
      right: Math.max(source.right, (box.x + box.width) / GRID), bottom: Math.max(source.bottom, (box.y + box.height) / GRID),
    };
    setMeasured((previous) => previous?.part === part && previous.symbol === symbol
      && JSON.stringify(previous.bounds) === JSON.stringify(bounds) ? previous : { part, symbol, bounds });
    onBounds?.(part, symbol, { left: bounds.left + part.at.x, top: bounds.top + part.at.y,
      right: bounds.right + part.at.x, bottom: bounds.bottom + part.at.y });
  }, [part, symbol, onBounds]);
  useLayoutEffect(measure, [measure]);
  return { ref, measure, bounds: measured?.part === part && measured.symbol === symbol ? measured.bounds : orientedBounds(part, localBounds(part, symbol)) };
}
