import { useMemo, useRef, useState } from "react";
import type { Snapshot } from "../types";
import { connections, InstrumentLeads, voltageChannels, useLeads } from "./InstrumentLeads";
import { useControlledInstrument } from "./InstrumentProvider";
import { useInstrumentPreferences } from "./useInstrumentPreferences";
import { InstrumentPanel } from "./controls/InstrumentPanel";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { GeneratorControls, GeneratorDisplay } from "./GeneratorControls";
import { editGenerator, type GeneratorKey, type GeneratorPatch, type GeneratorSettings } from "./generatorTypes";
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
  const [selected, select] = useState(0);
  const [probes, connect] = useLeads(() => [0, 1].map(() => ({ positive: "", reference: "ground" })));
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
  const wave = settings.channels[selected];

  async function send(command: GeneratorKey)
  {
    const editing = typeof command === "object" && "patch" in command;
    const channel = editing ? command.channel :
      typeof command === "object" && "entry" in command ? command.entry.channel : undefined;
    if (channel) { channelEdits.current[channel - 1]++; }
    if (editing)
    {
      pending.current++;
      setDraft(previous => editGenerator(previous ?? settings, command));
    }
    try
    {
      const result = await generator(command);
      report("");
      if (command === "reset" || (typeof command === "object" &&
        ("entry" in command || "settings" in command || "patch" in command)))
      { prefs.save(() => result.settings); }
    }
    catch (why) { report(why instanceof Error ? why.message : String(why)); }
    finally
    {
      if (channel) { channelEdits.current[channel - 1]--; }
      if (editing && --pending.current === 0) { setDraft(undefined); }
    }
  }
  function change(patch: GeneratorPatch)
  {
    void send({ channel: selected ? 2 : 1, patch });
  }

  return <>
    <div className="gen-tabs vi-summary" role="tablist" aria-label="Generator channels">
      {([0, 1] as const).map(i => <button key={i} type="button" className="vi-key" role="tab"
        data-channel={i ? "ch2" : "ch1"} aria-selected={selected === i} aria-label={"CH" + (i + 1)}
        tabIndex={selected === i ? 0 : -1} onClick={() => select(i)}
        onKeyDown={event =>
        {
          if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) { return; }
          const index = event.key === "Home" ? 0 : event.key === "End" ? 1 : 1 - i;
          event.preventDefault();
          select(index);
          event.currentTarget.parentElement?.querySelectorAll("button")[index].focus();
        }}>
        CH{i + 1} · {settings.channels[i].shape.toUpperCase()}
        <small>{panel?.enabled[i] ? "On" : "Off"}</small>
      </button>)}
    </div>
    {view.state === "error" ? <PanelKey onPress={() => refresh(retry + 1)}>Retry</PanelKey> :
      !panel ? <Indicator state="connecting" /> : <GeneratorDisplay preview={panel.preview[selected]} selected={selected} />}
    {(view.state === "error" || error) && <span role="alert">{view.state === "error" ? view.message : error}</span>}
    <GeneratorControls key={selected} wave={wave} change={change} disabled={!panel} channel={selected ? 2 : 1}
      timing={panel?.timing?.[selected]} enabled={!!panel?.enabled[selected]} fire={send}
      hasPendingEdit={() => channelEdits.current[selected] > 0}
      rms={panel?.rmsVolts?.[selected]} dbm={panel?.dbm?.[selected]}
      enter={value => send({ entry: { channel: selected ? 2 : 1, value } })} />
    <div className="gen-leads">
      <InstrumentLeads nodes={nodes} probes={probes} selected={selected} label="Output"
        change={next => { report(""); connect(next); }} />
    </div>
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
