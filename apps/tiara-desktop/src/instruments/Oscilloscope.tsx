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
import { connections, InstrumentLeads, voltageChannels, useLeads } from "./InstrumentLeads";
import { ScopeSpectrum } from "./SpectrumPlot";
import { ScopeTrigger } from "./ScopeTrigger.tsx";
import { ScopeAcquisition } from "./ScopeAcquisition";
import "./scope.css";
import "./scopeTools.css";
import { useScopeSession } from "./scopeSession";
import { ScopeAnalysis } from "./analysis/ScopeAnalysis";
import { analysisInputs, evaluate, palette, type ScopeView } from "./scopeView";
import { ScopeFiles } from "./ScopeFiles";
import { ScreenTools, ExtraPanes } from "./ScopeScreen";
import { zoomRange } from "./scopeProjection";
import { ScopeMath } from "./ScopeMath";

type Preferences = Extract<ReturnType<typeof useInstrumentPreferences<"oscilloscope">>, { settings: ScopeSettings }>;

export function Oscilloscope({ sheet, focusRequest, onClose }: {
  sheet: Snapshot; focusRequest: object; onClose: () => void;
})
{
  const prefs = useInstrumentPreferences("oscilloscope", 1);
  const [left, dock] = useState(false);
  return <div className="scope-window" data-left={left}>
    <InstrumentPanel name="Oscilloscope" label="Simulated oscilloscope" model="4 CH · Simulated"
      closeLabel="Close oscilloscope" onClose={onClose} dismissOnEscape focusRequest={focusRequest} collapsible>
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
  const [probes, connect] = useLeads(() => colors.map((_, i) => ({
    positive: i === 0 && sheet.selected.length === 1 && nodes.has("wire/" + sheet.selected[0]) ? "wire/" + sheet.selected[0] : "",
    reference: "ground",
  })));
  const [error, report] = useState("");
  const [draft, setDraft] = useState<ScopeSettings>();
  const pending = useRef(0);
  const [retry, refresh] = useState(0);
  const channels = voltageChannels(nodes, probes);
  const circuit = useMemo(() => JSON.stringify([retry, sheet.parts, sheet.wires, sheet.netNames, sheet.virtualLabels, sheet.notes]), [sheet, retry]);
  const { view, scope } = useControlledInstrument({
    channels, mode: { type: "waveform" }, scope: { initial, circuit }, frames: 1, stepPs: 1,
  });
  const panel = view.state === "live" ? view.device.scope : undefined;
  const monitor = useRef<HTMLDivElement>(null);
  const session = useScopeSession();
  const [tool, switchTool] = useState("Channels");
  const [viewOptions, setOptions] = useState(session.view);
  function edit(changes: Partial<ScopeView>)
  {
    session.view = { ...session.view, ...changes };
    setOptions(session.view);
  }

  const settings = draft ?? panel?.settings ?? prefs.settings;
  const display = panel?.frames?.settings ?? settings;
  const results = useMemo(() => evaluate(panel && { ...panel, settings: display }, viewOptions.math, viewOptions.references),
    [panel?.capture, panel?.stored, display, viewOptions.math, viewOptions.references]);
  const roll = settings.acquisition?.mode === "roll";
  const segments = settings.acquisition?.mode === "segments";
  const activeView = roll || segments ? { ...viewOptions, xy: { ...viewOptions.xy, enabled: false },
    screen: { ...viewOptions.screen, sideXY: false } } : viewOptions;
  const zoom = roll ? undefined : zoomRange(panel?.capture, activeView.screen);
  const replay = panel?.frames?.selected != null;
  const { connected, triggered } = scopeInputs(settings, channels);
  const running = !!panel && panel.mode !== "stop";

  async function send(command: ScopeControl)
  {
    // Keep rapid dial turns cumulative while the stream serializes commands.
    if (typeof command === "object" && "settings" in command) { pending.current++; setDraft(command.settings); }
    try
    {
      const result = await scope(command);
      report("");
      if ((typeof command === "object" && "settings" in command) || command === "autoSetup") { prefs.save(() => result.settings); }
    }
    catch (why) { report(why instanceof Error ? why.message : String(why)); }
    finally { if (typeof command === "object" && "settings" in command && --pending.current === 0) { setDraft(undefined); } }
  }
  const controls = { settings, scope: panel, change: (settings: ScopeSettings) => send({ settings }), selected, send };
  return <>
    <div className="scope-actions vi-summary">
      {view.state === "error" ? <PanelKey onPress={() => refresh(retry + 1)}>Retry</PanelKey> :
        !panel ? <Indicator state="connecting" /> :
        !connected ? <Indicator state="disconnected" detail="Choose a probe and enable its channel." /> :
        !roll && !triggered && (!settings.trigger.auto || panel.mode === "single") ? <Indicator state="disconnected" detail="Trigger source" /> :
        <Indicator state={running ? "live" : "stopped"} detail={replay ? "Replay" : panel.mode === "single" ? "Armed" :
          !panel.capture ? running ? "Waiting for trigger" : undefined :
          panel.capture.forced ? "Forced" : panel.capture.triggerSeconds === null ? "Free run" : "Triggered"} />}
      <PanelKey disabled={!panel || replay || (!running && (!connected || (!roll && !settings.trigger.auto && !triggered)))}
        pressed={running} onPress={() => send(running ? "stop" : "run")}>{running ? "Stop" : "Run"}</PanelKey>
      <PanelKey disabled={!panel || replay || roll || segments || !triggered} pressed={panel?.mode === "single"} onPress={() => send("single")}>Single</PanelKey>
      <PanelKey disabled={!panel?.capture} onPress={() => send("autoSetup")}>Auto setup</PanelKey>
      <PanelKey disabled={!panel?.capture} onPress={() => send("store")}>Store</PanelKey>
      {panel?.stored && <PanelKey onPress={() => send("clearStorage")}>Clear stored</PanelKey>}
      <PanelKey disabled={!panel?.capture} onPress={() => send("reset")}>Clear</PanelKey>
      <PanelKey onPress={move}>Move {left ? "right" : "left"}</PanelKey>
    </div>
    {(view.state === "error" || error) && <span role="alert">{view.state === "error" ? view.message : error}</span>}
    {panel && connected && !triggered && !roll && <small>Connect the trigger source for Single and Normal.</small>}
    <div className="scope-body">
      <div className="scope-monitor" ref={monitor}>
        {viewOptions.screen.main && <ScopeDisplay view={activeView} results={results} selected={selected} settings={display} scope={panel} zoom={zoom} />}
        <ExtraPanes view={activeView} results={results} scope={panel} settings={display} zoom={zoom} />
        {results.map((result, i) => result.spectrum &&
          <ScopeSpectrum key={i} curve={viewOptions.math[i]} result={result} color={palette[i]} />)}
        <div className="scope-channels">
          {display.channels.map((channel, i) => <PanelKey key={i} channel={colors[i]} pressed={i === selected} onPress={() => select(i)}>
            {channel.label || "CH" + (i + 1)}
            <strong>{readingText(channel.voltsPerDiv, channel.unit ?? "V")}/div</strong>
            <small>{!channel.enabled ? "Off" : nodes.get(probes[i].positive)?.label && nodes.has(probes[i].reference)
              ? nodes.get(probes[i].positive)?.label : "Disconnected"}</small>
          </PanelKey>)}
        </div>
      </div>
      <div className="scope-controls">
        <nav className="scope-tabs" aria-label="Scope tools">
          {["Channels", "Acquire", "Trigger", "Math", "Analyze", "Display", "Files"].map(name =>
            <button type="button" key={name} disabled={name === "Trigger" && roll} aria-pressed={name === tool} onClick={e => { e.currentTarget.closest(".scope-controls")?.scrollTo(0, 0); switchTool(name); }}>{name}</button>)}
        </nav>
        {tool === "Trigger" && !roll && <div className="scope-tool"><ScopeTrigger {...controls} /></div>}
        <div className="scope-tool" hidden={tool !== "Analyze"}>
          <ScopeAnalysis {...controls} zoom={zoom} settings={display} {...analysisInputs(viewOptions, results)} />
        </div>
        <div className="scope-tool" hidden={tool !== "Acquire"}>
          <ScopeAcquisition {...controls} />
        </div>
        {tool === "Channels" && <>
        <div className="scope-pair">
          <InstrumentLeads nodes={nodes} probes={probes} selected={selected} label="Probe"
            change={next => { report(""); connect(next); }} />
        </div>
        <ScopeControls xy={activeView.xy} settings={settings} selected={selected} disabled={!panel || replay} change={settings => send({ settings })} />
        </>}
        <div className="scope-tool" hidden={tool !== "Math"}>
          <ScopeMath view={viewOptions} edit={edit} results={results} />
        </div>
        <div className="scope-tool" hidden={tool !== "Files"}>
          <ScopeFiles scope={panel} settings={display} view={viewOptions} edit={edit} panel={monitor} zoom={zoom}
            load={async next => {
              const result = await scope({ settings: next });
              prefs.save(() => result.settings);
            }} />
        </div>
        {tool === "Display" && <div className="scope-tool"><ScreenTools view={viewOptions} edit={edit} roll={roll} segments={segments} /></div>}
      </div>
    </div>
  </>;
}
