import { useCallback, useLayoutEffect, useRef, useState } from "react";
import { localBounds, orientedBounds, symbolMeasurement } from "./symbolGeometry";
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
    const { bounds, world } = symbolMeasurement(source, box, part.at);
    setMeasured((previous) => previous?.part === part && previous.symbol === symbol
      && JSON.stringify(previous.bounds) === JSON.stringify(bounds) ? previous : { part, symbol, bounds });
    onBounds?.(part, symbol, world);
  }, [part, symbol, onBounds]);
  useLayoutEffect(measure, [measure]);
  return { ref, measure, bounds: measured?.part === part && measured.symbol === symbol ? measured.bounds : orientedBounds(part, localBounds(part, symbol)) };
}
