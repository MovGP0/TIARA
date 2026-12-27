import { useMemo, useRef, useState } from "react";
import type { Snapshot } from "../types";
import { connections, InstrumentLeads, voltageChannels, useLeads } from "./InstrumentLeads";
import { useControlledInstrument } from "./InstrumentProvider";
import { useInstrumentPreferences } from "./useInstrumentPreferences";
import { InstrumentPanel } from "./controls/InstrumentPanel";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { GeneratorControls, GeneratorDisplay } from "./GeneratorControls";
import { GeneratorCounter } from "./GeneratorCounter";
import { GeneratorLinks } from "./GeneratorLinks";
import { GeneratorSync } from "./GeneratorSync";
import {
  couplingActive, defaultCounter, defaultCoupling, editGenerator, editSyncOutput,
  type GeneratorKey, type GeneratorPatch, type GeneratorSettings,
} from "./generatorTypes";
import "./generator.css";

type Preferences = Extract<ReturnType<typeof useInstrumentPreferences<"generator">>, { settings: GeneratorSettings }>;

export function FunctionGenerator({ sheet, focusRequest, onClose }: {
  sheet: Snapshot; focusRequest: object; onClose: () => void;
})
{
  const prefs = useInstrumentPreferences("generator", 1);
  return <div className="gen-window">
    <InstrumentPanel name="Function generator" label="Simulated function generator" model="2 CH · Simulated"
      closeLabel="Close function generator" onClose={onClose} dismissOnEscape focusRequest={focusRequest} collapsible>
      {prefs.state === "loading" ? <Indicator state="connecting" /> : prefs.state === "error" ?
        <><Indicator state="error" detail={prefs.message} /><PanelKey onPress={prefs.reload}>Reload</PanelKey></> :
        <Panel sheet={sheet} prefs={prefs} />}
    </InstrumentPanel>
  </div>;
}

function Panel({ sheet, prefs }: { sheet: Snapshot; prefs: Preferences })
{
  const nodes = useMemo(() => connections(sheet), [sheet]);
  const [initial] = useState(prefs.settings);
  const [selectedTab, select] = useState(0);
  const [linkBusy, setLinkBusy] = useState(false);
  const [copyRevision, setCopyRevision] = useState(0);
  // Two outputs, the counter input, then the two auxiliary sync pairs.
  const [probes, connect] = useLeads(() => Array.from({ length: 5 }, () => ({ positive: "", reference: "ground" })));
  const [error, report] = useState("");
  const [draft, setDraft] = useState<GeneratorSettings>();
  const pending = useRef(0);
  const channelEdits = useRef([0, 0]);
  const [retry, refresh] = useState(0);
  const channels = voltageChannels(nodes, probes);
  const circuit = useMemo(() => JSON.stringify([retry, sheet.parts, sheet.wires, sheet.netNames, sheet.virtualLabels, sheet.notes]), [sheet, retry]);
  const { view, generator } = useControlledInstrument({
    channels, mode: { type: "waveform" }, generator: { initial, circuit }, frames: 1, stepPs: 1,
  });
  const panel = view.state === "live" ? view.device.generator : undefined;
  const settings = draft ?? panel?.settings ?? prefs.settings;
  const tracking = (settings.track ?? "off") !== "off";
  const selected = tracking ? 0 : selectedTab;
  // Tracking shares a clock and a trigger. The device reports an off
  // state on a disabled output, even when its partner is running.
  const live = tracking && !panel?.enabled[0] && panel?.enabled[1] ? 1 : selected;
  const wave = settings.channels[selected];

  async function send(command: GeneratorKey)
  {
    const editing = typeof command === "object" && "patch" in command;
    const counter = typeof command === "object" && "counterPatch" in command ? command.counterPatch : undefined;
    const sync = typeof command === "object" && "syncPatch" in command ? command.syncPatch : undefined;
    const couple = typeof command === "object" && "couple" in command ? command.couple : undefined;
    const replace = typeof command === "object" && ("track" in command || "copy" in command);
    const channel = editing ? command.channel :
      typeof command === "object" && "entry" in command ? command.entry.channel : undefined;
    if (channel) { channelEdits.current[channel - 1]++; }
    if (replace) { setLinkBusy(true); }
    const optimistic = editing || couple || counter || sync;
    if (optimistic)
    {
      pending.current++;
      setDraft(previous =>
      {
        const base = previous ?? settings;
        if (sync) { return { ...base, syncOutputs: editSyncOutput(base, sync) }; }
        if (counter) { return { ...base, counter: { ...(base.counter ?? defaultCounter), ...counter } }; }
        // A blur may immediately be followed by enabling that relation.
        // Keep its exact value visible until the last command completes.
        if (couple) { return { ...base, coupling: { ...(base.coupling ?? defaultCoupling), [couple.axis]: couple.relation } }; }
        return editing ? editGenerator(base, command) : base;
      });
    }
    try
    {
      const result = await generator(command);
      report("");
      if (replace && "track" in command) { select(0); }
      if (replace && "copy" in command && command.copy.from !== selected + 1) { setCopyRevision(v => v + 1); }
      if (command === "reset" || replace || optimistic || channel ||
        (typeof command === "object" && ("settings" in command || "counterSettings" in command || "syncOutput" in command)))
      { prefs.save(() => result.settings); }
    }
    catch (why) { report(why instanceof Error ? why.message : String(why)); }
    finally
    {
      if (channel) { channelEdits.current[channel - 1]--; }
      if (replace) { setLinkBusy(false); }
      if (optimistic && --pending.current === 0) { setDraft(undefined); }
    }
  }
  function change(patch: GeneratorPatch)
  {
    void send({ channel: selected ? 2 : 1, patch });
  }

  return <>
    <div className="gen-tabs vi-summary" role="tablist" aria-label="Generator channels">
      {(tracking ? [0] : [0, 1]).map(i => <button key={i} type="button" className="vi-key" role="tab"
        data-channel={i ? "ch2" : "ch1"} aria-selected={selected === i} aria-label={"CH" + (i + 1)}
        tabIndex={selected === i ? 0 : -1} onClick={() => select(i)}
        onKeyDown={event =>
        {
          if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) { return; }
          const index = tracking || event.key === "Home" ? 0 : event.key === "End" ? 1 : 1 - i;
          event.preventDefault();
          select(index);
          event.currentTarget.parentElement?.querySelectorAll("button")[index].focus();
        }}>
        CH{i + 1} · {settings.channels[i].shape.toUpperCase()}
        <small>{panel?.enabled[i] ? "On" : "Off"}</small>
      </button>)}
      {tracking && <span className="gen-follower" role="presentation">
        CH2 · {settings.track === "invert" ? "Inverted" : "Tracking"}
        <small>{panel?.enabled[1] ? "On" : "Off"}</small>
      </span>}
    </div>
    <GeneratorLinks settings={settings} disabled={!panel || linkBusy} send={send} />
    <GeneratorCounter panel={panel?.counter} settings={settings.counter} applied={panel?.settings.counter}
      send={send} hasPendingEdit={() => pending.current > 0}>
      <InstrumentLeads nodes={nodes} probes={probes} selected={2} numbered={false}
        label="Counter input (+)" reference="Counter reference (−)" change={next => { report(""); connect(next); }} />
    </GeneratorCounter>
    <GeneratorSync panel={panel} settings={settings} send={send} hasPendingEdit={() => pending.current > 0}
      leads={channel => <InstrumentLeads nodes={nodes} probes={probes} selected={channel + 2} numbered={false}
        label={"CH" + channel + " sync output (+)"} reference={"CH" + channel + " sync reference (−)"}
        change={next => { report(""); connect(next); }} />} />
    {view.state === "error" ? <PanelKey onPress={() => refresh(retry + 1)}>Retry</PanelKey> :
      !panel ? <Indicator state="connecting" /> : <GeneratorDisplay preview={panel.preview[selected]} selected={selected}
        tracked={tracking ? panel.preview[1] : undefined} />}
    {(view.state === "error" || error) && <span role="alert">{view.state === "error" ? view.message : error}</span>}
    <GeneratorControls key={selected + "-" + copyRevision} wave={wave} change={change} disabled={!panel || linkBusy}
      channel={selected ? 2 : 1} coupling={settings.coupling}
      timing={panel?.timing?.[live]} enabled={!!panel?.enabled[live]} fire={send}
      hasPendingEdit={() => channelEdits.current[selected] > 0 || (couplingActive(settings.coupling) &&
        (pending.current > 0 || channelEdits.current[1 - selected] > 0))}
      rms={panel?.rmsVolts?.[selected]} dbm={panel?.dbm?.[selected]}
      enter={value => send({ entry: { channel: selected ? 2 : 1, value } })} />
    {(tracking ? [0, 1] : [selected]).map(index => <div key={index} className="gen-leads" data-tracked={tracking}>
      {tracking && <strong>CH{index + 1}</strong>}
      <InstrumentLeads nodes={nodes} probes={probes} selected={index} label="Output"
        change={next => { report(""); connect(next); }} />
    </div>)}
    <div className="gen-row">
      {([1, 2] as const).map(channel => <PanelKey key={channel} channel={channel === 1 ? "ch1" : "ch2"}
        disabled={!panel || !channels.some(c => c.number === channel)} pressed={!!panel?.enabled[channel - 1]}
        onPress={() => send({ output: { channel, enabled: !panel?.enabled[channel - 1] } })}>
        Output {channel}
      </PanelKey>)}
      <PanelKey disabled={!panel} onPress={() => send("sync")}>Sync phase</PanelKey>
      <PanelKey disabled={!panel} onPress={() => send("reset")}>Reset</PanelKey>
    </div>
  </>;
}
