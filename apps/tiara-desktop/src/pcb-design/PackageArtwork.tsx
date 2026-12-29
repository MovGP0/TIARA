import { Mark } from "../parts/FootprintLayers";
import type { LegendLayer, Package } from "./types";

const names: Record<LegendLayer, string> = {
  frontSilk: "F.SilkS", backSilk: "B.SilkS", frontAssembly: "F.Fab", backAssembly: "B.Fab",
};

export function hasArtwork(part: Package, layer: LegendLayer)
{
  return part.graphics?.some(item => item.layer === names[layer]) ?? false;
}

export function PackageArtwork({ part, layer }: { part: Package; layer: LegendLayer })
{
  if (!hasArtwork(part, layer)) { return null; }
  return <g data-package-ink={part.reference} data-ink-layer={layer} pointerEvents="none">
    {part.graphics?.map((item, index) => item.layer === names[layer] &&
      <Mark key={index} drawing={item.drawing} />)}
  </g>;
}
