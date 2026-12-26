import { MonitorAlerts } from "./SupplyMonitor";
import { useDigitalLeads } from "./SupplyTrigger";
import { useMemo, useRef, useState } from "react";
import type { Snapshot } from "../types";
import { connections, InstrumentLeads, voltageChannels, useLeads } from "./InstrumentLeads";
import { useControlledInstrument } from "./InstrumentProvider";
import { useUnit } from "./DeviceContext";
import { useInstrumentPreferences } from "./useInstrumentPreferences";
import { InstrumentPanel } from "./controls/InstrumentPanel";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import type { PowerControl, PowerDevice, PowerReading, PowerSettings } from "./powerTypes";
import { follows } from "./powerTypes";
import { advanceTicks, maxPs, tickPs, tickSeconds, type Tick } from "./powerClock";
import { LoadControls } from "./LoadControls";
import { LoadWaveform } from "./LoadWaveform";
import { SupplySetup } from "./SupplySetup";
import "./power.css";

type Preferences = Extract<ReturnType<typeof useInstrumentPreferences<PowerDevice>>, { settings: PowerSettings }>;
const colors = ["ch1", "ch2", "ch3"] as const;

export function PowerPanel({ sheet, focusRequest, onClose, device }: {
  sheet: Snapshot; focusRequest: object; onClose: () => void; device: PowerDevice;
})
{
  const prefs = useInstrumentPreferences(device, 1);
  const name = device === "supply" ? "DC power supply" : "Electronic load";
  return <div className="power-window" data-device={device}>
    <InstrumentPanel name={name} label={"Simulated " + name} model="Simulated"
      closeLabel={"Close " + name} onClose={onClose} dismissOnEscape focusRequest={focusRequest} collapsible>
      {prefs.state === "loading" ? <Indicator state="connecting" /> : prefs.state === "error" ?
        <><Indicator state="error" detail={prefs.message} /><PanelKey onPress={prefs.reload}>Reload</PanelKey></> :
        <DevicePanel sheet={sheet} prefs={prefs} device={device} />}
    </InstrumentPanel>
  </div>;
}

function Readings({ reading, load }: { reading?: PowerReading; load: boolean })
{
  if (!reading) { return <small>—</small>; }
  const show = !["off", "waiting", "open"].includes(reading.state);
  return <>
    <b data-trip={!!reading.trip}>{reading.trip ? reading.trip.toUpperCase() + " trip" : reading.state.toUpperCase()}</b>
    <strong>{show ? readingText(reading.volts, "V") : "— V"}</strong>
    <strong>{show ? readingText(reading.amperes, "A") : "— A"}</strong>
    <strong>{show ? readingText(reading.watts, "W") : "— W"}</strong>
    {load && <strong>{show && reading.ohms !== null ? readingText(reading.ohms, "Ω") : "— Ω"}</strong>}
  </>;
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
  return <section className="power-clock" aria-label="DC bench clock">
    <div className="power-keys">
      <span>Simulation time <b>{last == null ? "—" : tickSeconds(last) + " s"}</b></span>
      {complete ? <b>Clock limit reached</b> :
        <PanelKey disabled={busy} onPress={() => apply({ clockPaused: !paused })}>{paused ? "Resume clock" : "Pause clock"}</PanelKey>}
    </div>
    {paused && !complete && <>
      <div className="power-keys">
        <label>Advance by (s)<input type="text" inputMode="decimal" spellCheck={false} aria-invalid={delta === null}
          value={seconds} onChange={event => edit(event.target.value)} onKeyDown={event =>
          {
            if (event.key === "Enter" && delta !== null)
            {
              event.preventDefault();
              event.stopPropagation();
              void apply({ advancePs: delta });
            }
          }} /></label>
        <PanelKey disabled={busy || delta === null} onPress={() => delta !== null && apply({ advancePs: delta })}>Advance</PanelKey>
      </div>
      {delta === null ? <small role="alert">Enter 1 ps to 1000000 s in whole picoseconds, e.g. 0.000000000001 or 288000.</small> :
        <small>All DC instruments share this clock. {last == null && "The first step samples at zero. "}
          Each advance stops at the next scheduled event or dynamic sample if it occurs sooner.</small>}
    </>}
  </section>;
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
  const short = !!panel?.short;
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

  return <>
    {view.state === "error" ? <><span role="alert">{view.message}</span>
      <PanelKey onPress={() => refresh(retry + 1)}>Retry</PanelKey></> :
      !panel ? <Indicator state="connecting" /> : null}
    <div className="power-monitor vi-summary">
      {supply ? probes.map((_, i) => <PanelKey key={i} channel={colors[i]} pressed={selected === i} onPress={() => select(i)}>
        CH{i + 1} <Readings reading={panel?.readings[i]} load={false} />
      </PanelKey>) : <Readings reading={panel?.readings[0]} load />}
    </div>
    {supply && <MonitorAlerts monitors={panel?.monitors} />}
    {panel && view.state === "live" && <BenchClock last={view.lastPs} paused={view.clockPaused} send={send} />}
    {panel && "mode" in settings && <LoadWaveform waveform={panel.waveform} settings={settings}
      display={display => send({ display })} />}
    {error && <span role="alert">{error}</span>}
    {"channels" in settings ?
      <SupplySetup digital={digital} key={selected} selected={selected} settings={settings} panel={panel} send={send} /> :
      <LoadControls settings={settings} panel={panel} connected={connected} trigger={trigger => send({ trigger })}
        change={patch => send({ settings: { ...settings, ...patch } })} />}
    <div className="power-leads">
      <InstrumentLeads nodes={nodes} probes={probes} selected={selected} label="Positive" reference="Negative" numbered={supply}
        change={next => { report(""); connect(next); }} />
    </div>
    {"mode" in settings && <fieldset className="load-sense" disabled={!panel || panel.enabled[0]}>
      <label>Voltage sense<select value={settings.remoteSense ? "remote" : "local"}
        onChange={event => send({ settings: { ...settings, remoteSense: event.target.value === "remote" } })}>
        <option value="local">Local</option><option value="remote">Remote</option>
      </select></label>
      {!legacyPins && <div className="power-leads">
        <InstrumentLeads nodes={nodes} probes={probes} selected={1} label="Sense positive" reference="Sense negative"
          numbered={false} change={next => { report(""); connect(next); }} />
      </div>}
      {missingSense && <small role="alert">{legacyPins ? "Use a four-pin load for remote sense, or select Local." :
        "Connect both sense terminals at the source, or select Local."}</small>}
    </fieldset>}
    <div className="power-keys">
      {probes.slice(0, supply ? 3 : 1).map((_, i) =>
      {
        const channel = i + 1;
        const enabled = !!panel?.enabled[i];
        const linked = "channels" in settings && settings.tracking?.output && follows(settings.tracking, i);
        return <PanelKey key={i} channel={colors[i]} pressed={enabled}
          disabled={!panel || linked || (!enabled && (missingSense || !channels.some(c => c.number === channel)))}
          onPress={() => send({ output: { channel, enabled: !enabled } })}>
          {supply ? "Out " + channel : "Input"}
        </PanelKey>;
      })}
      {"mode" in settings && <PanelKey pressed={short}
        disabled={!panel?.enabled[0] || !connected || settings.dynamic || !!settings.program?.list || !!settings.test}
        onPress={() => send({ short: !short })}>Short</PanelKey>}
      {supply && <>
        <PanelKey disabled={!panel || !channels.some(c => c.number <= 3)} onPress={() => send({ all: true })}>All on</PanelKey>
        <PanelKey disabled={!panel} onPress={() => send({ all: false })}>All off</PanelKey>
      </>}
      <PanelKey disabled={!panel} onPress={() => send("reset")}>Reset trips</PanelKey>
    </div>
  </>;
}
