import { instrument_open_command, instrument_placement } from "../wasm.ts";
import { Activity, useLayoutEffect, useReducer, useRef } from "react";
import type { Snapshot } from "../types";
import type { Device } from "./preferenceTypes";
import { BenchInstrument } from "./PlacedInstruments";
import { QuickMeterPanel, type QuickDevice } from "./QuickMeters";
import { route, type Instrument, type InstrumentTab, type CloseInstrumentCommand, type OpenInstrumentCommand } from "./instrumentMessages";
import { ToolPanel, type ToolDock } from "../docking/ToolWindows";

import "./instrument-tabs.css";

type SessionPlacement = {
  active: boolean; label: string; close: CloseInstrumentCommand; add?: Instrument;
} & (
  | { quick: true; tab: InstrumentTab & { device: QuickDevice } }
  | { quick: false; tab: InstrumentTab & { device: Exclude<Device, QuickDevice> } }
);
type PlacementResponse = { tabs: InstrumentTab[]; sessions: SessionPlacement[] };

export function useInstrumentTabs(sheet: Snapshot)
{
  const [all, send] = useReducer(route, []);
  useLayoutEffect(() => send({ type: "CircuitChangedEvent", sheet }), [sheet]);
  function open(instrument: Instrument, source = sheet)
  {
    const command: Omit<OpenInstrumentCommand, "session"> | undefined = instrument_open_command(source, instrument);
    if (command) send({ ...command, session: crypto.randomUUID() });
  }
  const { tabs, sessions }: PlacementResponse = instrument_placement(sheet, all);
  const tools = sessions.map(({ tab, active, label, close }) => ({
    id: tab.session, active, label, close: () => send(close),
  }));
  return { all, tabs, open, send, tools, sessions };
}

type Props = {
  model: ReturnType<typeof useInstrumentTabs>; sheet: Snapshot; dismissOnEscape: boolean;
  onDismiss: () => void; dock: (id: string) => ToolDock;
};

export function InstrumentTabs(props: Props)
{
  return props.model.sessions.map(session => <Session key={session.tab.session} {...props} session={session} />);
}

function Session({ model, sheet, session, dismissOnEscape, onDismiss, dock }: Props & { session: SessionPlacement })
{
  const { tab, active: current, add } = session;
  const placement = dock(tab.session);
  const visible = placement.visible;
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
    model.send(session.close);
    onDismiss();
  };
  return <ToolPanel dock={placement}>
    <div ref={panel} id={tab.session} role="tabpanel" aria-labelledby={"tab-" + tab.session}
    className="instrument-view">
    <Activity mode={current ? "visible" : "hidden"}>
      {session.quick ? session.tab.id !== undefined && <QuickMeterPanel sheet={source}
        panel={session.tab as typeof session.tab & { id: number }}
        dismissOnEscape={dismissOnEscape} onDismiss={close} /> :
        <BenchInstrument sheet={source} request={session.tab} close={close} add={add && (() => model.open(add))} />}
    </Activity>
    </div>
  </ToolPanel>;
}
