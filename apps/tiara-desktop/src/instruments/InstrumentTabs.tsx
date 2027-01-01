import { Activity, useLayoutEffect, useReducer, useRef } from "react";
import type { Snapshot } from "../types";
import type { Device } from "./preferenceTypes";
import { BenchInstrument } from "./PlacedInstruments";
import { QuickMeterPanel } from "./QuickMeters";
import { route, type Instrument, type InstrumentTab } from "./instrumentMessages";
import { ToolPanel, type ToolDock } from "../docking/ToolWindows";

import "./instrument-tabs.css";

const names: Record<Device, string> = {
  voltmeter: "Voltmeter", ammeter: "Ammeter", impedance: "Impedance meter", lcr: "LCR meter",
  multimeter: "Multimeter", oscilloscope: "Oscilloscope", generator: "Function generator",
  supply: "Power supply", load: "Electronic load", pattern: "Digital generator", analyzer: "Logic analyzer",
  rf: "RF generator", xy: "XY recorder", spectrum: "Spectrum analyzer", signal: "Signal analyzer", network: "Network analyzer",
};

export function useInstrumentTabs(sheet: Snapshot)
{
  const [all, send] = useReducer(route, []);
  useLayoutEffect(() => send({ type: "CircuitChangedEvent", sheet }), [sheet]);
  function open(instrument: Instrument, source = sheet)
  {
    const owner = source.interactiveOwner;
    if (!owner) { return; }
    send({ type: "OpenInstrumentCommand", owner, documentId: source.documentId, instrument,
      kind: source.parts.find(part => part.id === instrument.id)?.kind, session: crypto.randomUUID() });
  }
  const tools = all.map(tab => {
    const active = tab.owner === sheet.interactiveOwner;
    const label = active && sheet.parts.find(part => part.id === tab.id)?.label;
    return { id: tab.session, active,
      label: names[tab.device] + (label ? " · " + label : tab.device === "multimeter" ? " " + tab.slot : ""),
      close: () => send({ type: "CloseInstrumentCommand", owner: tab.owner, session: tab.session }) };
  });
  return { all, tabs: all.filter(tab => tab.owner === sheet.interactiveOwner), open, send, tools };
}

type Props = {
  model: ReturnType<typeof useInstrumentTabs>; sheet: Snapshot; dismissOnEscape: boolean;
  onDismiss: () => void; dock: (id: string) => ToolDock;
};

export function InstrumentTabs(props: Props)
{
  return props.model.all.map(tab => <Session key={tab.session} {...props} tab={tab} />);
}

function Session({ model, sheet, tab, dismissOnEscape, onDismiss, dock }: Props & { tab: InstrumentTab })
{
  const placement = dock(tab.session);
  const visible = placement.visible;
  const current = sheet.interactiveOwner === tab.owner;
  const previous = useRef(sheet);
  const panel = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => { if (current) { previous.current = sheet; } }, [current, sheet]);
  useLayoutEffect(() => {
    if (!visible) { return; }
    document.getElementById("tab-" + tab.session)?.scrollIntoView({ block: "nearest", inline: "nearest" });
    panel.current?.querySelector<HTMLElement>(".vi-panel")?.focus({ preventScroll: true });
  }, [visible, tab]);
  const source = current ? sheet : previous.current;
  const close = () => {
    model.send({ type: "CloseInstrumentCommand", owner: tab.owner, session: tab.session });
    onDismiss();
  };
  const { device, id, slot } = tab;
  const quick = device === "voltmeter" || device === "ammeter" || device === "impedance" || device === "lcr";
  const add = device === "multimeter" && id === undefined &&
    model.tabs.filter(item => item.device === device && item.id === undefined).length === 1
    ? () => model.open({ device, slot: slot === 1 ? 2 : 1 }) : undefined;
  return <ToolPanel dock={placement}>
    <div ref={panel} id={tab.session} role="tabpanel" aria-labelledby={"tab-" + tab.session}
    className="instrument-view">
    <Activity mode={current ? "visible" : "hidden"}>
      {quick ? id !== undefined && <QuickMeterPanel sheet={source} panel={tab as typeof tab & { device: typeof device; id: number }}
        dismissOnEscape={dismissOnEscape} onDismiss={close} /> :
        <BenchInstrument sheet={source} request={tab as typeof tab & { device: typeof device }} close={close} add={add} />}
    </Activity>
    </div>
  </ToolPanel>;
}
