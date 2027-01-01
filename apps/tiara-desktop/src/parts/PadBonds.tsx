import { Rsx } from "../instruments/Rsx";
import type { Pin } from "./types";

export function PadBonds({ bonds, pins }: { bonds?: string[][]; pins: Pin[] })
{
  return <Rsx view="PadBonds" snapshot={{ bonds, pins }} />;
}
