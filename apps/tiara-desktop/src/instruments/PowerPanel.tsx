import { Rsx } from "./Rsx";
import { PowerSupply } from "./power_supply/PowerSupply";
import { useDigitalLeads } from "./power_supply/SupplyTrigger";
import { useMemo, useRef, useState } from "react";
import type { Snapshot } from "../types";
import { connections, InstrumentLeads, voltageChannels, useLeads } from "./InstrumentLeads";
import { useControlledInstrument } from "./InstrumentProvider";
import { useUnit } from "./DeviceContext";
import { useInstrumentPreferences } from "./useInstrumentPreferences";
import { InstrumentWindow } from "./controls/InstrumentPanel";
import { Indicator } from "./controls/PanelControls";
import type { PowerControl, PowerDevice, PowerSettings } from "./powerTypes";
import { advanceTicks, maxPs, tickPs, tickSeconds, type Tick } from "./powerClock";
import { ElectronicLoad } from "./electronic_load/ElectronicLoad";
import "./power.css";

type Preferences = Extract<ReturnType<typeof useInstrumentPreferences<PowerDevice>>, { settings: PowerSettings }>;

export function PowerPanel({ sheet, focusRequest, onClose, device }: {
  sheet: Snapshot; focusRequest: object; onClose: () => void; device: PowerDevice;
})
{
  const name = device === "supply" ? "DC power supply" : "Electronic load";
  return <InstrumentWindow frame="power-window" device={device} name={name} onClose={onClose} focusRequest={focusRequest}>
    {prefs => <DevicePanel sheet={sheet} prefs={prefs} device={device} />}
  </InstrumentWindow>;
}

function BenchClock({ last, paused, send }: {
  last?: Tick | null; paused?: boolean; send: (action: PowerControl) => Promise<void>;
})
{
  const [seconds, edit] = useState("1");
  const [busy, setBusy] = useState(false);
  const delta = advanceTicks(seconds);
  const complete = last != null && tickPs(last) === maxPs;
  async function apply(action: PowerControl)
  {
    if (busy) { return; }
    setBusy(true);
    try { await send(action); }
    finally { setBusy(false); }
  }
  type ClockCommand = { type: "EditCommand"; value: string } | { type: "PauseCommand" | "AdvanceCommand" };
  function dispatch(command: ClockCommand)
  {
    switch (command.type)
    {
      case "EditCommand": edit(command.value); break;
      case "PauseCommand": void apply({ clockPaused: !paused }); break;
      case "AdvanceCommand": if (delta !== null) { void apply({ advancePs: delta }); } break;
    }
  }
  return <Rsx view="BenchClock" snapshot={{ busy, complete, seconds, paused: !!paused,
    time: last == null ? null : tickSeconds(last), valid: delta !== null }} send={dispatch} />;
}

function DevicePanel({ sheet, prefs, device }: { sheet: Snapshot; prefs: Preferences; device: PowerDevice })
{
  const nodes = useMemo(() => connections(sheet), [sheet]);
  const supply = device === "supply";
  const [initial] = useState(prefs.settings);
  const [selected, select] = useState(0);
  const unit = useUnit();
  const [probes, connect] = useLeads(() => Array.from({ length: supply ? 3 : 2 },
    (_, i) => ({ positive: "", reference: supply || i === 0 ? "ground" : "" })));
  const [error, report] = useState("");
  const [draft, setDraft] = useState<PowerSettings>();
  const pending = useRef(0);
  const [retry, refresh] = useState(0);
  const digital = useDigitalLeads(nodes);
  const channels = voltageChannels(nodes, supply ? [...probes, ...digital.leads] : probes);
  const circuit = useMemo(() => JSON.stringify([retry, sheet.parts, sheet.wires, sheet.netNames, sheet.virtualLabels, sheet.notes]), [sheet, retry]);
  const { view, power } = useControlledInstrument({
    channels, mode: { type: "dc" }, power: { initial, circuit, device }, frames: 1, stepPs: 1,
  });
  const panel = view.state === "live" ? view.device[device] : undefined;
  const settings = draft ?? panel?.settings ?? prefs.settings;
  const missingSense = "mode" in settings && !!settings.remoteSense && !channels.some(c => c.number === 2);
  const connected = channels.some(c => c.number === 1) && !missingSense;
  const legacyPins = unit && unit.part.pins.length < 4;

  async function send(command: PowerControl)
  {
    const edit = typeof command === "object" && "settings" in command;
    if (edit) { pending.current++; setDraft(command.settings); }
    try
    {
      const result = await power(command);
      report("");
      if (edit) { prefs.save(() => result.settings); }
    }
    catch (why) { report(why instanceof Error ? why.message : String(why)); }
    finally { if (edit && --pending.current === 0) { setDraft(undefined); } }
  }

  const clock = panel && view.state === "live" && <BenchClock last={view.lastPs} paused={view.clockPaused} send={send} />;
  const leads = <InstrumentLeads nodes={nodes} probes={probes} selected={selected} label="Positive" reference="Negative"
    numbered={supply} change={next => { report(""); connect(next); }} />;
  const alert = error && <Rsx view="PowerNotice" snapshot={{ message: error, retry: false }} />;
  const status = view.state === "error" ?
    <Rsx view="PowerNotice" snapshot={{ message: view.message, retry: true }} send={() => refresh(retry + 1)} /> :
    !panel ? <Indicator state="connecting" /> : null;
  if ("channels" in settings) {
    return <>{status}<PowerSupply {...{ panel, settings, selected, select, send, digital, clock, leads }} error={alert}
      connected={probes.map((_, i) => channels.some(c => c.number === i + 1))} /></>;
  }
  const sense = !legacyPins && <InstrumentLeads nodes={nodes} probes={probes} selected={1}
    label="Sense positive" reference="Sense negative" numbered={false} change={next => { report(""); connect(next); }} />;
  return <>{status}<ElectronicLoad {...{ panel, settings, connected, clock, leads, sense, send, missingSense }}
    legacy={!!legacyPins} error={alert} /></>;
}
