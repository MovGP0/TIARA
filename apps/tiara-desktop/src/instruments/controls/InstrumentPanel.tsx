import { Indicator, PanelKey } from "./PanelControls";
import { useInstrumentPreferences } from "../useInstrumentPreferences";
import type { Device } from "../preferenceTypes";
import { Rsx } from "../Rsx";
import { useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { DeviceLog, useUnit } from "../DeviceContext";
import "./panel.css";

/** Shared chassis for TIARA instruments. Device controls live inside it. */
export function InstrumentPanel({ label, name, model, closeLabel, onClose, children, focusRequest, dismissOnEscape, collapsible }: {
  label: string; name: string; model: string; closeLabel: string; onClose: () => void; children: ReactNode;
  focusRequest?: object; dismissOnEscape?: boolean; collapsible?: boolean;
})
{
  const panel = useRef<HTMLElement>(null);
  const unit = useUnit();
  const reference = unit && unit.part.label !== name ? unit.part.label : "";
  const [collapsed, collapse] = useState(false);
  useLayoutEffect(() =>
  {
    if (focusRequest) { collapse(false); panel.current?.focus({ preventScroll: true }); }
  }, [focusRequest]);
  type PanelCommand = "Close" | { Collapse: boolean };
  return <section ref={panel} tabIndex={-1} className="vi-panel" data-collapsed={collapsible && collapsed}
    aria-label={reference ? reference + " · " + label : label} onKeyDown={event =>
  {
    if (event.target === event.currentTarget)
    {
      if (dismissOnEscape && event.key === "Escape") { event.preventDefault(); event.stopPropagation(); onClose(); }
      return;
    }
    if (!event.ctrlKey && !event.metaKey && !event.altKey) { event.stopPropagation(); }
  }}>
    <header><Rsx view="InstrumentHeader" snapshot={{ reference, name, model, close: closeLabel,
    collapsed: collapsible ? collapsed : undefined }}
    send={(c: PanelCommand) => c === "Close" ? onClose() : collapse(c.Collapse)} /></header>
    <DeviceLog />
    {children}
  </section>;
}

/** Schematic connections are read-only. Editable leads use Connector. */
export function FixedLeads({ connected, positive = "HI", common = "LO", branch }: {
  connected: boolean; positive?: string; common?: string; branch?: string | null;
})
{
  return <Rsx view="FixedLeads" snapshot={{ connected, positive, common, branch }} />;
}

// Session hooks and keyboard focus must stay mounted across minimize/restore.
export function InstrumentWindow<D extends Device>({ device, slot = 1, frame, name, model, left, focusRequest, onClose, children }: {
  device: D; slot?: number; frame: "scope-window" | "gen-window" | "bench-window" | "digital-window" | "power-window" | "dmm-bench";
  name: string; model?: string; left?: boolean; focusRequest: object; onClose: () => void;
  children: (prefs: Extract<ReturnType<typeof useInstrumentPreferences<D>>, { settings: unknown }>) => ReactNode;
}) {
  const prefs = useInstrumentPreferences(device, slot);
  const title = frame === "bench-window" || frame === "power-window" ? name : name.toLowerCase();
  return <div className={frame} data-device={device} data-left={left}>
    <InstrumentPanel name={name} model={model ? model + " · Simulated" : "Simulated"} label={"Simulated " + title}
      closeLabel={"Close " + title} onClose={onClose} focusRequest={focusRequest} dismissOnEscape collapsible>
      {prefs.state === "loading" ? <Indicator state="connecting" /> : prefs.state === "error" ?
        <><Indicator state="error" detail={prefs.message} /><PanelKey onPress={prefs.reload}>Reload</PanelKey></> :
        children(prefs)}
    </InstrumentPanel>
  </div>;
}
