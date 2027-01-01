import { Rsx } from "../Rsx";
import { useId, useMemo, useReducer, useState } from "react";
import { GeneratorSession } from "../../wasm.ts";
import { useUnit } from "../DeviceContext";
import type { Snapshot } from "../../types";
import { connections, InstrumentLeads, voltageChannels, useLeads } from "../InstrumentLeads";
import { useControlledInstrument } from "../InstrumentProvider";
import { useInstrumentPreferences } from "../useInstrumentPreferences";
import { InstrumentWindow } from "../controls/InstrumentPanel";
import type { GeneratorKey, GeneratorSettings } from "../generatorTypes";
import "./generator-counter.css";
import "./generator-sync.css";
import "./generator.css";

type Preferences = Extract<ReturnType<typeof useInstrumentPreferences<"generator">>, { settings: GeneratorSettings }>;

export function FunctionGenerator({ sheet, focusRequest, onClose }: {
  sheet: Snapshot; focusRequest: object; onClose: () => void;
})
{
  return <InstrumentWindow frame="gen-window" device="generator" name="Function generator" model="2 CH" focusRequest={focusRequest} onClose={onClose}>
    {prefs => <Panel sheet={sheet} prefs={prefs} />}
  </InstrumentWindow>;
}

interface GeneratorSnapshot {
  panel: object;
  links: object;
  controls: object;
  controlsKey: string;
  counter: object;
  sync: { selected?: 1 | 2 | null };
}
interface GeneratorRequest { id: number; key: GeneratorKey }

function Panel({ sheet, prefs }: { sheet: Snapshot; prefs: Preferences })
{
  const nodes = useMemo(() => connections(sheet), [sheet]);
  const [initial] = useState(prefs.settings);
  const [session] = useState(() => new GeneratorSession());
  const [, refresh] = useReducer((revision: number) => revision + 1, 0);
  const region = useId();
  const unit = useUnit();
  const retry = session.retry;
  // Two outputs, the counter input, then the two auxiliary sync pairs.
  const [probes, connect] = useLeads(() => Array.from({ length: 5 }, () => ({ positive: "", reference: "ground" })));
  const channels = voltageChannels(nodes, probes);
  const circuit = useMemo(() => JSON.stringify([retry, sheet.parts, sheet.wires, sheet.netNames, sheet.virtualLabels, sheet.notes]), [sheet, retry]);
  const { view, generator } = useControlledInstrument({
    channels, mode: { type: "waveform" }, generator: { initial, circuit }, frames: 1, stepPs: 1,
  });
  const panel = view.state === "live" ? view.device.generator : undefined;
  const snapshot: GeneratorSnapshot = JSON.parse(session.snapshot(JSON.stringify({
    region, pins: unit?.part.pins.length, channels: channels.map(channel => channel.number),
    panel, fallback: panel ? undefined : prefs.settings, failure: view.state === "error" ? view.message : undefined,
  })));

  function dispatch(source: "Panel" | "Links" | "Controls" | "Counter" | "Sync") {
    return async (command: unknown) => {
      const request = session.dispatch(JSON.stringify({
        event: { [source]: command }, settings: panel?.settings ?? prefs.settings, enabled: panel?.enabled,
      }));
      refresh();
      if (!request) { return; }
      const { id, key }: GeneratorRequest = JSON.parse(request);
      try {
        const result = await generator(key);
        if (session.finish(id, undefined)) { prefs.save(() => result.settings); }
      } catch (error) {
        session.finish(id, error instanceof Error ? error.message : String(error));
      } finally { refresh(); }
    };
  }

  const leads = (selected: number, label = "Output", reference?: string) =>
    <InstrumentLeads nodes={nodes} probes={probes} selected={selected} numbered={selected < 2}
      label={label} reference={reference} change={next => { session.clear_error(); connect(next); }} />;
  const channel = snapshot.sync.selected;
  return <Rsx view="WaveformGenerator" send={dispatch("Panel")} snapshot={snapshot.panel} slots={{
    links: <Rsx view="WaveformLinks" send={dispatch("Links")} snapshot={snapshot.links} />,
    counter: <Rsx view="WaveformCounter" send={dispatch("Counter")} snapshot={snapshot.counter}
      slots={{ leads: leads(2, "Counter input (+)", "Counter reference (−)") }} />,
    sync: <Rsx view="WaveformSync" send={dispatch("Sync")} snapshot={snapshot.sync}
      slots={{ leads: channel && leads(channel + 2, "CH" + channel + " sync output (+)", "CH" + channel + " sync reference (−)") }} />,
    controls: <Rsx key={snapshot.controlsKey} view="WaveformControls" send={dispatch("Controls")} snapshot={snapshot.controls} />,
    first: leads(0), second: leads(1),
  }} />;
}
