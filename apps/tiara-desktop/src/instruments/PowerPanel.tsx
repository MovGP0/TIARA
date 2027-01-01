import { useMemo, useRef, useState } from "react";
import { power_panel_event, power_panel_layout, power_panel_wiring } from "../wasm.ts";
import type { Snapshot } from "../types";
import { Rsx } from "./Rsx";
import { PowerSupply } from "./power_supply/PowerSupply";
import { useDigitalLeads } from "./power_supply/SupplyTrigger";
import { connections, InstrumentLeads, voltageChannels, useLeads, type Leads } from "./InstrumentLeads";
import { useControlledInstrument } from "./InstrumentProvider";
import { useUnit } from "./DeviceContext";
import type { useInstrumentPreferences } from "./useInstrumentPreferences";
import { InstrumentWindow } from "./controls/InstrumentPanel";
import { Indicator } from "./controls/PanelControls";
import type { PowerControl, PowerDevice, PowerSettings } from "./powerTypes";
import { ElectronicLoad } from "./electronic_load/ElectronicLoad";
import "./power.css";

type Preferences = Extract<ReturnType<typeof useInstrumentPreferences<PowerDevice>>, { settings: PowerSettings }>;
type Layout = { name: string; supply: boolean; probes: Leads[] };
type Wiring = { outputs: boolean[]; connected: boolean; missingSense: boolean; legacy: boolean };
type PanelEvent = { type: "SelectChannel"; index: number } | { type: "Reconnect" | "Retry" } |
  { type: "Submit"; command: PowerControl } | { type: "Finished"; token: number; error?: string };
type PanelState = { selected: number; retry: number; error: string; draft: PowerSettings | null; clock: number | null };
type PanelResponse = { state: PanelState; token: number | null; save: boolean };

export function PowerPanel({ sheet, focusRequest, onClose, device }: {
  sheet: Snapshot; focusRequest: object; onClose: () => void; device: PowerDevice;
}) {
  const layout: Layout = useMemo(() => JSON.parse(power_panel_layout(JSON.stringify(device))), [device]);
  return <InstrumentWindow frame="power-window" device={device} name={layout.name} onClose={onClose} focusRequest={focusRequest}>
    {prefs => <DevicePanel key={device} sheet={sheet} prefs={prefs} device={device} layout={layout} />}
  </InstrumentWindow>;
}

function usePanel() {
  const [state, update] = useState<PanelState>(() =>
    JSON.parse(power_panel_event(undefined, JSON.stringify({ type: "Reconnect" }))).state);
  const latest = useRef(state);
  function dispatch(event: PanelEvent) {
    const response: PanelResponse = JSON.parse(power_panel_event(JSON.stringify(latest.current), JSON.stringify(event)));
    latest.current = response.state;
    update(response.state);
    return response;
  }
  return { state, dispatch };
}

function DevicePanel({ sheet, prefs, device, layout }: {
  sheet: Snapshot; prefs: Preferences; device: PowerDevice; layout: Layout;
}) {
  const nodes = useMemo(() => connections(sheet), [sheet]);
  const [initial] = useState(prefs.settings);
  const { state: { selected, retry, error, draft, clock: pending }, dispatch } = usePanel();
  const unit = useUnit();
  const [probes, connect] = useLeads(layout.probes);
  const digital = useDigitalLeads(nodes);
  const channels = voltageChannels(nodes, layout.supply ? [...probes, ...digital.leads] : probes);
  const circuit = useMemo(() => JSON.stringify([retry, sheet.parts, sheet.wires, sheet.netNames, sheet.virtualLabels, sheet.notes]), [sheet, retry]);
  const { view, power } = useControlledInstrument({
    channels, mode: { type: "dc" }, power: { initial, circuit, device }, frames: 1, stepPs: 1,
  });
  const panel = view.state === "live" ? view.device[device] : undefined;
  const settings = draft ?? panel?.settings ?? prefs.settings;
  const { outputs, connected, missingSense, legacy }: Wiring = JSON.parse(power_panel_wiring(JSON.stringify({
    channels: channels.map(channel => channel.number), probes: probes.length, pins: unit?.part.pins.length,
    remoteSense: "mode" in settings && settings.remoteSense,
  })));

  async function send(command: PowerControl) {
    const { token } = dispatch({ type: "Submit", command });
    if (token === null) return;
    try {
      const result = await power(command);
      if (dispatch({ type: "Finished", token }).save) prefs.save(() => result.settings);
    } catch (why) {
      dispatch({ type: "Finished", token, error: why instanceof Error ? why.message : String(why) });
    }
  }

  function change(next: Leads[]) {
    dispatch({ type: "Reconnect" });
    connect(next);
  }
  const clock = panel && view.state === "live" && <Rsx view="BenchClock" send={send}
    snapshot={{ last: view.lastPs, paused: view.clockPaused, busy: pending !== null }} />;
  const leads = <InstrumentLeads nodes={nodes} probes={probes} selected={selected} label="Positive" reference="Negative"
    numbered={layout.supply} change={change} />;
  const alert = error && <Rsx view="PowerNotice" snapshot={{ message: error, retry: false }} />;
  const status = view.state === "error" ?
    <Rsx view="PowerNotice" snapshot={{ message: view.message, retry: true }} send={() => dispatch({ type: "Retry" })} /> :
    !panel ? <Indicator state="connecting" /> : null;
  if ("channels" in settings) {
    return <>{status}<PowerSupply {...{ panel, settings, selected, send, digital, clock, leads }} error={alert}
      select={index => dispatch({ type: "SelectChannel", index })} connected={outputs} /></>;
  }
  const sense = !legacy && <InstrumentLeads nodes={nodes} probes={probes} selected={1}
    label="Sense positive" reference="Sense negative" numbered={false} change={change} />;
  return <>{status}<ElectronicLoad {...{ panel, settings, connected, clock, leads, sense, send, missingSense, legacy }}
    error={alert} /></>;
}
