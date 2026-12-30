import { pinStacks } from "./parts/pinStacks";
import { displayedPartValue } from "./partValue";
import type { DisplayOptions } from "./Schematic";
import type { Part, PartSymbol } from "./types";
import { useMemo } from "react";
import { GRID } from "./geometry";
import { draftDefinition, draftRail, draftSymbols } from "./draftSymbols";
import { NativeBody } from "./NativeBody";
import { NativeTexts } from "./NativeText";
import { angles, localBounds, orientedBounds, orientPoint } from "./symbolGeometry";
import { useSymbolBounds } from "./useSymbolBounds";
import type { OnSymbolBounds } from "./useSymbolBounds";

// TIARA-owned geometric SVG symbols. Pin endpoints match the Rust palette.
// No OpenIdea, JetBrains or installed TINA image assets are used.
export function SymbolBody({ kind, part, compact }: { kind?: string; part?: Part; compact?: boolean })
{
  const definition = part ? draftDefinition(part) : draftSymbols[kind ?? "unknown"];
  return definition ? <g data-symbol-body>{definition.elements.map((element, index) => element.type === "path"
    ? <path key={index} d={element.d} /> : <circle key={index} cx={element.cx} cy={element.cy} r={element.r} />)}
    {definition.instrument && !compact && definition.pins.map(pin =>
      <text key={pin.name} x={pin.x < 0 ? -43 : 43} y={pin.y * GRID + 3} style={{ fontSize: 10 }}
        stroke="none" fill="currentColor" textAnchor={pin.x < 0 ? "start" : "end"}>{pin.name}</text>)}
  </g>
    : <g className="unknown-symbol" data-symbol-body><rect x="-28" y="-18" width="56" height="36" rx="4" /><text x="0" y="5" textAnchor="middle">?</text></g>;
}

function Body({ part, symbol, native }: { part: Part; symbol?: PartSymbol; native: boolean })
{
  return symbol?.available ? <NativeBody symbol={symbol} />
    : <SymbolBody part={!native && symbol?.class == null && !part.registry ? part : undefined} />;
}

function connectionPoints(part: Part, symbol?: PartSymbol)
{
  const library = symbol?.primitives.find(p => p.type === "library");
  if (!library) { return part.pins; }
  const { pins } = library.drawing;
  const { stacks } = pinStacks(pins);
  return part.pins.filter((_,i) => stacks ? stacks.has(pins[i]) : !pins[i]?.hidden);
}

function PackageNumbers({ part, symbol }: { part: Part; symbol?: PartSymbol })
{
  const pads = symbol?.packagePads;
  if (part.hidden || !symbol?.available || !pads || pads.length !== part.pins.length) { return null; }
  const bounds = orientedBounds(part, localBounds(part, symbol));
  // Orient the anchor with the pin, leaving the text upright and outside
  // the measured group so toggling numbers never moves the part label.
  return <>{part.pins.map((pin, index) =>
  {
    if (!pads[index].length) { return null; }
    const { x, y } = orientPoint(part, pin.offset);
    const horizontal = Math.min(x - bounds.left, bounds.right - x) <= Math.min(y - bounds.top, bounds.bottom - y);
    const right = horizontal && x - bounds.left > bounds.right - x;
    const top = !horizontal && y - bounds.top < bounds.bottom - y;
    return <text key={index} className="package-number" textAnchor={right ? "end" : "start"}
      x={x * GRID + (right ? -4 : 4)} y={y * GRID + (top ? 10 : -4)}>{pads[index].join(", ")}</text>;
  })}</>;
}

export function PartDrawing({ part, selected, targeted, controlled, symbol, native, onBounds, print = false, liveValue, meter, display, examFault, outsideGroup }: { part: Part; display?: DisplayOptions; selected: boolean; targeted?: boolean; controlled?: boolean; symbol?: PartSymbol; native: boolean; onBounds?: OnSymbolBounds; print?: boolean; liveValue?: string; meter?: boolean; examFault?: string; outsideGroup?: boolean })
{
  const { bounds, ref, measure } = useSymbolBounds(part, symbol, onBounds);
  const hit = { x: (bounds.left - 0.75) * GRID, y: (bounds.top - 0.75) * GRID,
    width: (bounds.right - bounds.left + 1.5) * GRID, height: (bounds.bottom - bounds.top + 1.5) * GRID };
  // A pad number can extend above the topmost pin after rotation. Keep
  // the same clearance when numbers are off so toggling never moves text.
  const padClearance = symbol?.packagePads?.some(pads => pads.length) ? GRID : 0;
  const labelY = Math.min(-30, bounds.top * GRID - 24 - padClearance);
  const rail = !native && symbol?.class == null ? draftRail(part) : undefined;
  const side = rail && orientPoint(part, { x: 0, y: rail.group === "Power" ? -1 : 1 });
  return <g className={`part ${selected ? "selected" : ""} ${part.hidden ? "hidden-part" : ""}`}
    {...(meter && { role: "button", tabIndex: 0, "aria-label": "Open meter " + (part.label || part.id) })}
    data-automatic={!print && symbol?.automatic ? true : undefined}
    data-outside-group={outsideGroup || undefined}
    data-part-id={part.id} data-exam-fault={examFault} transform={`translate(${part.at.x * 12} ${part.at.y * 12})`}>
    <title>{examFault !== undefined ? `${part.label} · Fault ${part.value} → ${examFault}` : symbol?.notices.join(" ") || part.label}</title>
    {!print && <rect className="part-hit" {...hit} />}
    {targeted && <rect data-optimization-target className="optimization-target-box" aria-label={`Optimization target ${part.label}`} {...hit} rx="6" />}
    {controlled && <rect data-control-object className="control-object-box" aria-label={`Control object ${part.label}`}
      x={hit.x - 4} y={hit.y - 4} width={hit.width + 8} height={hit.height + 8} rx="8" />}
    {selected && <rect className="selection-box" {...hit} rx="6" />}
    <g ref={ref} data-complete-symbol>
      <g data-part-geometry transform={`rotate(${angles[part.rotation]}) scale(${part.mirrored ? -1 : 1} 1)`}>
        <Body part={part} symbol={symbol} native={native} />
        {connectionPoints(part,symbol).map((pin, index) => <circle key={index} className="pin" cx={pin.offset.x * 12} cy={pin.offset.y * 12} r="2.5" />)}
      </g>
      <NativeTexts part={part} symbol={symbol} onLayout={measure} />
    </g>
    {display?.packageNumbers && <PackageNumbers part={part} symbol={symbol} />}
    {rail && side ? display?.labels !== false && <text className="part-label"
      textAnchor={side.x < 0 ? "end" : side.x > 0 ? "start" : "middle"}
      x={side.x < 0 ? bounds.left * GRID - 6 : side.x > 0 ? bounds.right * GRID + 6 : 0}
      y={side.y < 0 ? bounds.top * GRID - 6 : side.y > 0 ? bounds.bottom * GRID + 15 : 4}>{part.value || rail.label}</text>
      : <>
        {display?.labels !== false && <text className="part-label" x="12" y={labelY}>{part.label}</text>}
        {(examFault !== undefined || display?.values !== false) && <text className="part-value" x="12" y={labelY + 15}>{examFault ?? liveValue ?? displayedPartValue(part, display?.units, display?.tolerance ? part.tolerancePercent : undefined)}</text>}
      </>}
  </g>;
}

export function SymbolPreview({ part, symbol, native }: { part: Part; symbol?: PartSymbol; native: boolean })
{
  const canonical = useMemo<Part>(() => ({ ...part, rotation: "None", mirrored: false }), [part]);
  const { bounds, ref, measure } = useSymbolBounds(canonical, symbol);
  return <svg viewBox={`${bounds.left * GRID - 6} ${bounds.top * GRID - 6} ${(bounds.right - bounds.left) * GRID + 12} ${(bounds.bottom - bounds.top) * GRID + 12}`}>
    <g ref={ref}>
      <Body part={canonical} symbol={symbol} native={native} />
      {connectionPoints(part,symbol).map((pin, index) => <circle key={index} cx={pin.offset.x * GRID} cy={pin.offset.y * GRID} r="2" />)}
      <NativeTexts part={canonical} symbol={symbol} onLayout={measure} />
    </g>
  </svg>;
}
