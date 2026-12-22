import { useRef, type ReactNode } from "react";
import "./controls.css";

export type Channel = "ch1" | "ch2" | "ch3" | "ch4" | "positive" | "common";
type IndicatorState = "live" | "stopped" | "disconnected" | "held" | "error" | "connecting";

export function Indicator({ state, detail }: { state: IndicatorState; detail?: string })
{
  return <div role="status" className="vi-status" data-state={state}>
    <strong>{state}</strong>{detail && <span>{detail}</span>}
  </div>;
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

export function PanelKey({ children, onPress, pressed, disabled, channel, alternate }: KeyProps)
{
  const down = useRef<number | null>(null);
  return <button type="button" className="vi-key" disabled={disabled}
    title={alternate && "Hold for " + alternate.label}
    onPointerDown={event => { down.current = event.isPrimary && event.button === 0 ? event.timeStamp : null; }}
    onPointerCancel={() => { down.current = null; }}
    onClick={event =>
    {
      const long = event.detail > 0 && down.current !== null && event.timeStamp - down.current > 1000;
      down.current = null;
      if (long && alternate) { alternate.press(); } else { onPress(); }
    }}
    aria-pressed={pressed} data-channel={channel}>
    {pressed !== undefined && <span className="vi-lamp" aria-hidden="true" />}{children}
  </button>;
}

interface ConnectorProps
{
  label: string;
  channel: Channel;
  connection?: string;
  disabled?: boolean;
  onPress: () => void;
}

export function Connector({ label, channel, connection, disabled, onPress }: ConnectorProps)
{
  return <button className="vi-terminal" type="button" data-channel={channel} disabled={disabled}
    onClick={onPress} data-connected={!!connection}>
    <span aria-hidden="true" /><strong>{label}</strong>
    <small>{connection || "Disconnected"}</small>
  </button>;
}

export function TraceLabel({ channel, children }: { channel: Channel; children: ReactNode })
{
  return <span className="vi-trace" data-channel={channel}>{children}</span>;
}
