import { memo } from "react";
import { Rsx } from "../instruments/Rsx";
import type { Layer, Layout } from "./types";

export interface Layers
{
  silk: boolean;
  assembly: boolean;
  copper: boolean;
  holes: boolean;
  outline: boolean;
  mirror: boolean;
}

export const BoardPrintArtwork = memo(function BoardPrintArtwork({ layout, side, layers, mono, board }: {
  layout: Layout; side: Layer; layers: Layers; mono: boolean; board?: boolean;
})
{
  return <Rsx svg view="BoardPrintArtwork" snapshot={{ layout, side, layers, mono, board }} />;
});
