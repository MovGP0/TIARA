import type { ReactNode } from "react";
import { Rsx } from "../Rsx";
import "./controls.css";

export type Channel = "ch1" | "ch2" | "ch3" | "ch4" | "positive" | "common";
type IndicatorState = "live" | "stopped" | "disconnected" | "held" | "error" | "connecting";

export function Indicator({ state, detail }: { state: IndicatorState; detail?: string })
{
  return <Rsx view="PanelIndicator" snapshot={{ state, detail }} />;
}

interface KeyProps
{
  children: ReactNode;
  onPress: () => void;
  pressed?: boolean;
  disabled?: boolean;
  channel?: Channel;
  alternate?: { label: string; press: () => void };
}

type PressCommand = "Press" | "Alternate";

export function PanelKey({ children, onPress, pressed, disabled = false, channel, alternate }: KeyProps)
{
  const text = typeof children === "string" ? children : undefined;
  return <Rsx view="PanelKey" snapshot={{ text, pressed, disabled, channel, alternate: alternate?.label }}
    slots={text === undefined ? { content: children } : undefined}
    send={(command: PressCommand) => command === "Alternate" && alternate ? alternate.press() : onPress()} />;
}

interface ConnectorProps
{
  label: string;
  channel: Channel;
  connection?: string;
  disabled?: boolean;
  onPress: () => void;
}

export function Connector({ label, channel, connection, disabled = false, onPress }: ConnectorProps)
{
  return <Rsx view="PanelConnector" snapshot={{ label, channel, connection, disabled }} send={() => onPress()} />;
}

export function TraceLabel({ channel, children }: { channel: Channel; children: ReactNode })
{
  const text = typeof children === "string" ? children : undefined;
  return <Rsx view="TraceLabel" snapshot={{ text, channel }} slots={text === undefined ? { content: children } : undefined} />;
}
