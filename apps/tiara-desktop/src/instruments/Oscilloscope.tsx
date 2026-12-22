import { useMemo, useRef, useState } from "react";
import type { Snapshot } from "../types";
import { useControlledInstrument } from "./InstrumentProvider";
import { useInstrumentPreferences } from "./useInstrumentPreferences";
import { InstrumentPanel } from "./controls/InstrumentPanel";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { ScopeDisplay, colors } from "./ScopeDisplay";
import { ScopeControls } from "./ScopeControls";
import type { ScopeControl, ScopeSettings } from "./scopeTypes";
import { scopeInputs } from "./scopeTypes";
import type { Channel, Terminal } from "./types";
import "./scope.css";

type Preferences = Extract<ReturnType<typeof useInstrumentPreferences<"oscilloscope">>, { settings: ScopeSettings }>;
type Probe = { positive: string; reference: string };
type Node = { label: string; terminal: Terminal };

function connections(sheet: Snapshot)
{
  const nodes = new Map<string, Node>();
  nodes.set("ground", { label: "Ground", terminal: { type: "ground" } });
  for (const part of sheet.parts)
  {
    if (part.hidden) { continue; }
    for (const { name } of part.pins)
    {
      nodes.set("pin/" + part.id + "/" + name, { label: (part.label || part.kind + " #" + part.id) + " · " + name,
        terminal: { type: "pin", value: { part: part.id, name } } });
    }
  }
  for (const wire of sheet.wires)
  {
    if (wire.kind !== "Wire") { continue; }
    const label = sheet.netNames?.find(net => net.wire === wire.id)?.name;
    nodes.set("wire/" + wire.id, { label: (label ? label + " · " : "") + "Wire " + wire.id,
      terminal: { type: "wire", value: wire.id } });
  }
  return nodes;
}

export function Oscilloscope({ sheet, focusRequest, onClose }: {
  sheet: Snapshot; focusRequest: object; onClose: () => void;
})
{
  const prefs = useInstrumentPreferences("oscilloscope", 1);
  const [left, dock] = useState(false);
  return <div className="scope-window" data-left={left}>
    <InstrumentPanel name="Oscilloscope" label="Simulated oscilloscope" model="4 CH · Simulated"
      closeLabel="Close oscilloscope" onClose={onClose} dismissOnEscape focusRequest={focusRequest}>
      {prefs.state === "loading" ? <Indicator state="connecting" /> : prefs.state === "error" ?
        <><Indicator state="error" detail={prefs.message} /><PanelKey onPress={prefs.reload}>Reload</PanelKey></> :
        <Panel sheet={sheet} prefs={prefs} left={left} move={() => dock(!left)} />}
    </InstrumentPanel>
  </div>;
}

function Panel({ sheet, prefs, left, move }: { sheet: Snapshot; prefs: Preferences; left: boolean; move: () => void })
{
  const nodes = useMemo(() => connections(sheet), [sheet]);
  const [initial] = useState(prefs.settings);
  const [selected, select] = useState(0);
  const [probes, connect] = useState<Probe[]>(() => colors.map((_, i) => ({
    positive: i === 0 && sheet.selected.length === 1 && nodes.has("wire/" + sheet.selected[0]) ? "wire/" + sheet.selected[0] : "",
    reference: "ground",
  })));
  const [error, report] = useState("");
  const [draft, setDraft] = useState<ScopeSettings>();
  const pending = useRef(0);
  const [retry, refresh] = useState(0);
  const channels: Channel[] = [];
  probes.forEach(({ positive, reference }, index) =>
  {
    const a = nodes.get(positive)?.terminal;
    const b = nodes.get(reference)?.terminal;
    if (a && b) { channels.push({ number: index + 1, port: { type: "voltage", leads: [a, b] } }); }
  });
  const circuit = useMemo(() => JSON.stringify([retry, sheet.parts, sheet.wires, sheet.netNames, sheet.notes]), [sheet, retry]);
  const { view, scope } = useControlledInstrument({
    channels, mode: { type: "waveform" }, scope: { initial, circuit }, frames: 1, stepPs: 1,
  });
  const panel = view.state === "live" ? view.device.scope : undefined;
  const settings = draft ?? panel?.settings ?? prefs.settings;
  const { connected, triggered } = scopeInputs(settings, channels);
  const running = !!panel && panel.mode !== "stop";

  async function send(command: ScopeControl)
  {
    // Keep rapid dial turns cumulative while the stream serializes commands.
    if (typeof command === "object") { pending.current++; setDraft(command.settings); }
    try
    {
      const result = await scope(command);
      report("");
      if (typeof command === "object" || command === "autoSetup") { prefs.save(() => result.settings); }
    }
    catch (why) { report(why instanceof Error ? why.message : String(why)); }
    finally { if (typeof command === "object" && --pending.current === 0) { setDraft(undefined); } }
  }
  function lead(field: keyof Probe, label: string)
  {
    const id = probes[selected][field];
    return <label>{label}<select aria-label={"CH" + (selected + 1) + " " + label.toLowerCase()}
      value={id} onChange={event =>
      {
        const value = event.target.value;
        report("");
        connect(probes.map((probe, i) => i === selected ? { ...probe, [field]: value } : probe));
      }}>
      <option value="">Disconnected</option>
      {id && !nodes.has(id) && <option value={id} disabled>Missing terminal</option>}
      {[...nodes].map(([value, node]) => <option key={value} value={value}>{node.label}</option>)}
    </select></label>;
  }
  return <>
    <div className="scope-actions">
      {view.state === "error" ? <PanelKey onPress={() => refresh(retry + 1)}>Retry</PanelKey> :
        !panel ? <Indicator state="connecting" /> :
        !connected ? <Indicator state="disconnected" detail="Choose a probe and enable its channel." /> :
        !triggered && (!settings.trigger.auto || panel.mode === "single") ? <Indicator state="disconnected" detail="Trigger source" /> :
        <Indicator state={running ? "live" : "stopped"} detail={panel.mode === "single" ? "Armed" :
          !panel.capture ? running ? "Waiting for trigger" : undefined :
          panel.capture.triggerSeconds === null ? "Free run" : "Triggered"} />}
      <PanelKey disabled={!panel || (!running && (!connected || (!settings.trigger.auto && !triggered)))}
        pressed={running} onPress={() => send(running ? "stop" : "run")}>{running ? "Stop" : "Run"}</PanelKey>
      <PanelKey disabled={!panel || !triggered} pressed={panel?.mode === "single"} onPress={() => send("single")}>Single</PanelKey>
      <PanelKey disabled={!panel?.capture} onPress={() => send("autoSetup")}>Auto setup</PanelKey>
      <PanelKey disabled={!panel?.capture} onPress={() => send("store")}>Store</PanelKey>
      {panel?.stored && <PanelKey onPress={() => send("clearStorage")}>Clear stored</PanelKey>}
      <PanelKey disabled={!panel?.capture} onPress={() => send("reset")}>Clear</PanelKey>
      <PanelKey onPress={move}>Move {left ? "right" : "left"}</PanelKey>
    </div>
    {(view.state === "error" || error) && <span role="alert">{view.state === "error" ? view.message : error}</span>}
    {panel && connected && !triggered && <small>Connect and enable the trigger source for Single and Normal.</small>}
    <div className="scope-body">
      <div className="scope-monitor">
        <ScopeDisplay selected={selected} settings={settings} scope={panel} />
        <div className="scope-channels">
          {settings.channels.map((channel, i) => <PanelKey key={i} channel={colors[i]} pressed={i === selected} onPress={() => select(i)}>
            CH{i + 1}
            <strong>{readingText(channel.voltsPerDiv, "V")}/div</strong>
            <small>{!channel.enabled ? "Off" : nodes.get(probes[i].positive)?.label && nodes.has(probes[i].reference)
              ? nodes.get(probes[i].positive)?.label : "Disconnected"}</small>
          </PanelKey>)}
        </div>
      </div>
      <div className="scope-controls">
        <div className="scope-pair">{lead("positive", "Probe")}{lead("reference", "Reference")}</div>
        <ScopeControls settings={settings} selected={selected} disabled={!panel} change={settings => send({ settings })} />
      </div>
    </div>
  </>;
}
