import { Rsx } from "./Rsx";
import { bounds, type Network, type NetworkControl, type NetworkSettings } from "./networkTypes";
import "./NetworkLimits.css";

type Axis = "magnitude" | "phase" | "unwrapped" | "delay" | "swr";
type Segment<T> = {
  axis: Axis; kind: "upper" | "lower" | "off"; startHz: T; stopHz: T; start: T; stop: T;
};
export interface Limits { enabled: boolean; visible: boolean; segments: Segment<number>[] }
export interface LimitStatus {
  config: Limits;
  status: "off" | "pending" | "pass" | "fail";
  checked: number;
  violations: { axis: Axis; index: number }[];
}
type Props = { panel?: Network; settings: NetworkSettings; send: (action: NetworkControl) => Promise<void> };
const empty: Limits = { enabled: false, visible: false, segments: [] };

export function NetworkLimits({ settings, panel, send }: Props)
{
  const {startHz, stopHz} = bounds(settings);
  const config = panel?.limits?.config ?? empty;
  // Reset drafts only when the committed table or display changes.
  return <Rsx view="NetworkLimits" key={JSON.stringify([settings.format, config])}
    snapshot={{config, format: settings.format, start: startHz, stop: stopHz}} send={send} />;
}
