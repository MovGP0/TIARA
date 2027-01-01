import { Rsx } from "../Rsx";
import { ScopePanelState, scope_active_view } from "../../wasm.ts";
import { useMemo, useRef, useState, useReducer } from "react";
import type { Snapshot } from "../../types";
import { useControlledInstrument } from "../InstrumentProvider";
import { useInstrumentPreferences } from "../useInstrumentPreferences";
import { InstrumentWindow } from "../controls/InstrumentPanel";
import { ScopeDisplay, colors } from "./ScopeDisplay";
import { ScopeControls } from "./ScopeControls";
import type { ScopeControl, ScopeSettings } from "../scopeTypes";
import { scopeInputs } from "../scopeTypes";
import { connections, InstrumentLeads, voltageChannels, useLeads } from "../InstrumentLeads";
import { ScopeSpectrum } from "../SpectrumPlot";
import { ScopeTrigger } from "./ScopeTrigger.tsx";
import { ScopeAcquisition } from "./ScopeAcquisition";
import "../scope.css";
import "../scopeTools.css";
import { useScopeSession } from "../scopeSession";
import { ScopeAnalysis } from "../analysis/ScopeAnalysis";
import { analysisInputs, evaluate, palette, type ScopeView } from "../scopeView";
import { ScopeFiles } from "./ScopeFiles";
import { ScreenTools } from "./ScopeScreen";
import { zoomRange } from "../scopeProjection";
import { ScopeMath } from "./ScopeMath";

type Preferences = Extract<ReturnType<typeof useInstrumentPreferences<"oscilloscope">>, { settings: ScopeSettings }>;

export function Oscilloscope({ sheet, focusRequest, onClose }: {
  sheet: Snapshot; focusRequest: object; onClose: () => void;
})
{
  const [left, dock] = useState(false);
  return <InstrumentWindow frame="scope-window" device="oscilloscope" name="Oscilloscope" model="4 CH" left={left} focusRequest={focusRequest} onClose={onClose}>
    {prefs => <Panel sheet={sheet} prefs={prefs} left={left} move={() => dock(!left)} />}
  </InstrumentWindow>;
}

function Panel({ sheet, prefs, left, move }: { sheet: Snapshot; prefs: Preferences; left: boolean; move: () => void })
{
  const nodes = useMemo(() => connections(sheet), [sheet]);
  const [initial] = useState(prefs.settings);
  const [state] = useState(() => new ScopePanelState());
  const [, redraw] = useReducer(n => n + 1, 0);
  const { selected, retry } = state;
  const [probes, connect] = useLeads(() => colors.map((_, i) => ({
    positive: i === 0 && sheet.selected.length === 1 && nodes.has("wire/" + sheet.selected[0]) ? "wire/" + sheet.selected[0] : "",
    reference: "ground",
  })));
  const channels = voltageChannels(nodes, probes);
  const circuit = useMemo(() => JSON.stringify([retry, sheet.parts, sheet.wires, sheet.netNames, sheet.virtualLabels, sheet.notes]), [sheet, retry]);
  const { view, scope } = useControlledInstrument({
    channels, mode: { type: "waveform" }, scope: { initial, circuit }, frames: 1, stepPs: 1,
  });
  const panel = view.state === "live" ? view.device.scope : undefined;
  const monitor = useRef<HTMLDivElement>(null);
  const session = useScopeSession();
  const [viewOptions, setOptions] = useState(session.view);
  function edit(changes: Partial<ScopeView>)
  {
    session.view = { ...session.view, ...changes };
    setOptions(session.view);
  }

  const settings: ScopeSettings = state.draft ?? panel?.settings ?? prefs.settings;
  const display = panel?.frames?.settings ?? settings;
  const results = useMemo(() => evaluate(panel && { ...panel, settings: display }, viewOptions.math, viewOptions.references),
    [panel?.capture, panel?.stored, display, viewOptions.math, viewOptions.references]);
  const { activeView, roll, segments }: { activeView: ScopeView; roll: boolean; segments: boolean } =
    scope_active_view(viewOptions, settings.acquisition?.mode);
  const zoom = roll ? undefined : zoomRange(panel?.capture, activeView.screen);
  const replay = panel?.frames?.selected != null;
  const { connected, triggered } = scopeInputs(settings, channels);


  async function send(command: ScopeControl)
  {
    const save = state.begin(command);
    if (save) { redraw(); }
    let error = "";
    try {
      const result = await scope(command);
      if (save) { prefs.save(() => result.settings); }
    } catch (why) { error = why instanceof Error ? why.message : String(why); }
    finally { state.finish(command, error); redraw(); }
  }
  const controls = { settings, scope: panel, change: (settings: ScopeSettings) => send({ settings }), selected, send };
  type Command =
    | { type: "MoveCommand" | "RetryCommand" }
    | { type: "SelectChannelCommand"; index: number }
    | { type: "ScrollCommand" }
    | { type: "ScopeCommand"; operation: Extract<ScopeControl, string> };
  function dispatch(command: Command) {
    switch (command.type) {
      case "MoveCommand": return move();
      case "RetryCommand": state.retry++; return redraw();
      case "ScopeCommand": return send(command.operation);
      case "SelectChannelCommand": state.selected = command.index; return redraw();
      case "ScrollCommand":
        monitor.current?.nextElementSibling?.scrollTo(0, 0);
    }
  }
  const capture = panel?.capture;
  const summary = display.channels.map((channel, i) => ({
    ...channel,
    probe: nodes.has(probes[i].reference) ? nodes.get(probes[i].positive)?.label : undefined,
  }));
  return <Rsx view="Oscilloscope" send={dispatch} snapshot={{
    left, connected, triggered, roll, segments, replay, auto: settings.trigger.auto,
    error: view.state === "error" ? view.message : state.error, retry: view.state === "error",
    mode: panel?.mode, stored: !!panel?.stored,
    capture: capture && { forced: capture.forced, triggerSeconds: capture.triggerSeconds },
  }} slots={{
    monitor: <div className="scope-monitor" ref={monitor}>
      <ScopeDisplay view={activeView} results={results} selected={selected} settings={display} scope={panel} zoom={zoom} />
      {results.map((result, i) => result.spectrum &&
        <ScopeSpectrum key={i} curve={viewOptions.math[i]} result={result} color={palette[i]} />)}
      <Rsx view="ScopeChannels" snapshot={{ selected, channels: summary }} send={dispatch} />
    </div>,
    trigger: <ScopeTrigger {...controls} />,
    analysis: <ScopeAnalysis {...controls} zoom={zoom} settings={display} {...analysisInputs(viewOptions, results)} />,
    acquire: <ScopeAcquisition {...controls} />,
    leads: <InstrumentLeads nodes={nodes} probes={probes} selected={selected} label="Probe"
      change={next => { state.clear(); connect(next); }} />,
    controls: <ScopeControls xy={activeView.xy} settings={settings} selected={selected} disabled={!panel || replay} change={settings => send({ settings })} />,
    math: <ScopeMath view={viewOptions} edit={edit} results={results} />,
    files: <ScopeFiles scope={panel} settings={display} view={viewOptions} edit={edit} panel={monitor} zoom={zoom}
      load={async next => {
        const result = await scope({ settings: next });
        prefs.save(() => result.settings);
      }} />,
    display: <ScreenTools view={viewOptions} edit={edit} roll={roll} segments={segments} />,
  }} />;
}
