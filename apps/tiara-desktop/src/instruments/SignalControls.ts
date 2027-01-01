import type { SignalBand, SignalMask, SignalSettings } from "./signalTypes";
export type ChangeSignal = (patch: Partial<SignalSettings>) => void;

export function defaultMask(band?: SignalBand): SignalMask {
  return { startHz: band?.firstHz ?? 0, stopHz: band?.lastHz ?? 0, upper: [0.1, 0.1], lower: null, criterion: "inside" };
}
