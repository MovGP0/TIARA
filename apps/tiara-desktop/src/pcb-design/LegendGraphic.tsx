import { Rsx } from "../instruments/Rsx";
import type { Legend } from "./types";

export function LegendGraphic({ legend }: { legend: Legend })
{
  return <Rsx svg view="LegendGraphic" snapshot={legend} />;
}
