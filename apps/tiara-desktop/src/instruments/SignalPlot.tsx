import { Rsx } from "./Rsx";
import type { SignalCapture } from "./signalTypes";

export function TimeRecord({ capture }: { capture: SignalCapture }) {
  return <Rsx view="SignalCapture" snapshot={{ capture }} />;
}

export function SignalPlot({ capture, firstHz = 0 }: { capture?: SignalCapture | null; firstHz?: number }) {
  return <Rsx view="SignalCapture" snapshot={{ capture, firstHz }} />;
}
