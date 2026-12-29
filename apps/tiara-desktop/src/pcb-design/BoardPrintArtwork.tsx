import { memo } from "react";
import { LegendGraphic } from "./LegendGraphic";
import { hasArtwork, PackageArtwork } from "./PackageArtwork";
import type { Land, Layer, Layout, Package } from "./types";

export interface Layers
{
  silk: boolean;
  assembly: boolean;
  copper: boolean;
  holes: boolean;
  outline: boolean;
  mirror: boolean;
}

function padOn(pad: Land, side: Layer)
{
  return pad.kind !== "np_thru_hole" && pad.layers.some(layer => layer === "*.Cu" || layer === (side === "front" ? "F.Cu" : "B.Cu"));
}

function Pad({ pad, side, hole }: { pad: Land; side: Layer; hole: boolean })
{
  const face = !hole && side === "back" ? pad.stack?.back : undefined;
  const [dx, dy] = face?.offset ?? [0, 0];
  const [width, height] = hole ? pad.drill! : face?.size ?? pad.size;
  const shape = hole ? "oval" : face?.shape ?? pad.shape;
  const radius = shape === "rect" ? 0 : shape === "roundrect" ? pad.radius ?? 0 : Math.min(width, height) / 2;
  return <rect data-pad={pad.number} transform={"translate(" + pad.at.join(" ") + ") rotate(" + pad.angle + ")"}
    x={dx - width / 2} y={dy - height / 2} width={width} height={height} rx={radius} />;
}

// Bound the rounded contours in the package frame. The parent transform
// rotates the envelope, reference and pin marker together about the origin.
function envelope(part: Package)
{
  let left = Infinity, top = Infinity, right = -Infinity, bottom = -Infinity;
  for (const pad of part.pads)
  {
    const [x, y] = pad.at, [w, h] = pad.size;
    const angle = pad.angle * Math.PI / 180;
    const c = Math.abs(Math.cos(angle)), s = Math.abs(Math.sin(angle));
    const r = pad.shape === "oval" || pad.shape === "circle" ? Math.min(w, h) / 2 : pad.radius ?? 0;
    const dx = (w / 2 - r) * c + (h / 2 - r) * s + r;
    const dy = (w / 2 - r) * s + (h / 2 - r) * c + r;
    left = Math.min(left, x - dx); right = Math.max(right, x + dx);
    top = Math.min(top, y - dy); bottom = Math.max(bottom, y + dy);
  }
  return { x: left, y: top, width: right - left, height: bottom - top };
}

function Assembly({ part }: { part: Package })
{
  const box = envelope(part);
  const cx = box.x + box.width / 2, cy = box.y + box.height / 2;
  const pin = part.pads.find(pad => pad.number === "1");
  const size = Math.min(1.2, box.height / 2.2, box.width / Math.max(2, part.reference.length));
  const valueSize = Math.min(size * 0.78, box.width / Math.max(2, part.value.length * 0.8));
  const value = part.value && valueSize >= 0.45 && box.height > 1.8;
  return <g data-assembly={part.reference} fontFamily="Arial, sans-serif" textAnchor="middle" dominantBaseline="central">
    {!hasArtwork(part, "frontAssembly") &&
      <rect {...box} fill="none" stroke="currentColor" strokeWidth="0.11" strokeDasharray="0.5 0.18" />}
    {pin && <g data-pin-one={part.reference} transform={"translate(" + pin.at.join(" ") + ") rotate(" + pin.angle + ")"}>
      <path d="M-0.85 -0.85 H-0.12 L-0.85 -0.12 Z" transform={"scale(" + Math.min(...pin.size) / 2 + ")"}
        fill="currentColor" stroke="white" strokeWidth="0.1" />
    </g>}
    <g transform={"translate(" + cx + " " + cy + ")"} fill="currentColor" stroke="white" strokeWidth={size * 0.16} paintOrder="stroke">
      <text y={value ? -size * 0.48 : 0} fontSize={size} fontWeight="bold">{part.reference}</text>
      {value && <text y={size * 0.55} fontSize={valueSize}>{part.value}</text>}
    </g>
  </g>;
}

function origin(part: Package)
{
  return "translate(" + part.at!.join(" ") + ") rotate(" + part.rotation + ")";
}

export const BoardPrintArtwork = memo(function BoardPrintArtwork({ layout, side, layers, mono, board }: {
  layout: Layout; side: Layer; layers: Layers; mono: boolean; board?: boolean;
})
{
  const parts = layout.parts.filter(p => p.at);
  const copper = board ? "#d9aa63" : mono ? "black" : side === "front" ? "#b7522a" : "#23689b";
  const assembly = board ? "#a3f4fd" : mono ? "black" : "#263970";
  const silkColor = board ? "white" : "black";
  return <g data-artwork={side} transform={layers.mirror ? "translate(" + layout.width + " 0) scale(-1 1)" : undefined}>
    {layers.copper && <g data-output="copper" fill={copper}>
      {layout.tracks.map((track, i) => (track.layer ?? "front") === side &&
        <polyline key={i} data-net={track.net} points={track.points.join(" ")} fill="none"
          stroke={copper} strokeWidth={track.width} strokeLinecap="round" strokeLinejoin="round" />)}
      {parts.map(part => <g key={part.reference} data-package={part.reference} transform={origin(part)}>
        {part.pads.map((pad, i) => padOn(pad, side) && <Pad key={i} pad={pad} side={side} hole={false} />)}
      </g>)}
    </g>}
    {layers.holes && <g data-output="holes" fill={board ? "#101a26" : "white"} stroke="black" strokeWidth="0.08">
      {parts.map(part => <g key={part.reference} transform={origin(part)}>
        {part.pads.map((pad, i) => pad.drill && <Pad key={i} pad={pad} side={side} hole />)}
      </g>)}
    </g>}
    {layers.silk && <g data-output="silk" color={silkColor}>
      {parts.map(part => <g transform={origin(part)} key={part.reference}>
        <PackageArtwork part={part} layer={`${side}Silk`} />
      </g>)}
    </g>}
    {layers.assembly && <g data-output="assembly" color={assembly}>
      {parts.map(part => <g transform={origin(part)} key={part.reference}>
        <PackageArtwork part={part} layer={`${side}Assembly`} />
        {side === "front" && !!part.pads.length && <Assembly part={part} />}
      </g>)}
    </g>}
    {layout.legends?.map((legend, i) =>
    {
      const silk = legend.layer === side + "Silk";
      if (!(silk && layers.silk) && !(legend.layer === side + "Assembly" && layers.assembly)) { return null; }
      return <g key={i} color={silk ? silkColor : assembly}><LegendGraphic legend={legend} /></g>;
    })}
    {layers.outline && <rect data-output="outline" width={layout.width} height={layout.height} stroke="black" strokeWidth="0.12" fill="none" />}
  </g>;
});
