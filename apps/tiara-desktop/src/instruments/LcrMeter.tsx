import { useRef, useState } from "react";
import { useControlledInstrument } from "./InstrumentProvider";
import { useInstrumentPreferences } from "./useInstrumentPreferences";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { AngleThreshold, FormatSelectors } from "./LcrFormat";
import { LcrDisplay } from "./LcrDisplay";
import { LcrLimits } from "./LcrLimits";
import type { LcrControl, LcrPanel } from "./lcrTypes";
import type { LcrProfile } from "./preferenceTypes";
import type { SchematicMeter } from "./types";
import "./lcr.css";

type Preferences = Extract<ReturnType<typeof useInstrumentPreferences<"lcr">>, { settings: LcrProfile }>;

export function LcrMeter({ meter, slot }: { meter: SchematicMeter; slot: number })
{
  const prefs = useInstrumentPreferences("lcr", slot);
  const [stopped, stop] = useState(false);
  const [attempt, retry] = useState(0);
  if (!meter.connected) { return <Indicator state="disconnected" detail="Connect both meter terminals." />; }
  if (!meter.settings) { return <Indicator state="error" detail="Set a positive test frequency on the schematic." />; }
  if (prefs.state === "loading") { return <Indicator state="connecting" />; }
  if (prefs.state === "error")
  {
    return <><Indicator state="error" detail={prefs.message} /><PanelKey onPress={prefs.reload}>Reload</PanelKey></>;
  }
  return <>
    {stopped ? <Indicator state="stopped" /> :
      <Live key={attempt} meter={meter} prefs={prefs} retry={() => retry(attempt + 1)} />}
    <div className="lcr-row">
      <PanelKey onPress={() => stop(!stopped)}>{stopped ? "Run" : "Stop"}</PanelKey>
      <PanelKey disabled={prefs.state === "saving"} onPress={() => { prefs.reset(); stop(true); }}>Reset</PanelKey>
    </div>
  </>;
}

function Live({ meter, prefs, retry }: { meter: SchematicMeter; prefs: Preferences; retry: () => void })
{
  const [initial] = useState(() => meter.supportsDc || prefs.settings.settings.function !== "dcr" ? prefs.settings :
    { ...prefs.settings, settings: { ...prefs.settings.settings, function: "auto" as const } });
  const saved = useRef(initial);
  const [error, report] = useState("");
  const { view, press } = useControlledInstrument({ mode: { type: "impedance" }, frames: 1, stepPs: 1,
    channels: [{ number: 0, port: { type: "schematicLcr", meter: meter.id, profile: initial } }] });
  if (view.state === "error")
  {
    return <><Indicator state="error" detail={view.message} /><PanelKey onPress={retry}>Retry</PanelKey></>;
  }
  if (view.state !== "live") { return <Indicator state="connecting" />; }
  const reading = view.measurements.find(item => item.channel === 0);
  if (reading?.type !== "lcr") { return <Indicator state="error" detail="No LCR reading for this channel." />; }
  async function send(command: LcrControl)
  {
    try
    {
      const { profile } = await press(0, command);
      report("");
      if (JSON.stringify(saved.current) !== JSON.stringify(profile))
      {
        saved.current = profile;
        prefs.save(() => profile);
      }
    }
    catch (why) { report(why instanceof Error ? why.message : String(why)); }
  }
  return <>
    <LcrDisplay panel={reading.panel} />
    <FormatSelectors panel={reading.panel} send={send} />
    {error && <small role="alert">{error}</small>}
    <Keys panel={reading.panel} supportsDc={meter.supportsDc} send={send} />
  </>;
}

function Keys({ panel, supportsDc, send }: { panel: LcrPanel; supportsDc: boolean; send: (action: LcrControl) => void })
{
  const [sorting, sort] = useState(false);
  const { profile, recording, hold, prompt } = panel;
  const { defaults } = profile;
  const mode = profile.settings.function;
  const model = !["auto", "esr", "dcr"].includes(mode);
  const limit = () => sort(true);
  const toggle = () => send({ type: "model" });
  if (prompt)
  {
    return <div className="lcr-options">
      <small>Apply the ideal {prompt} standard to the virtual leads.</small>
      <div className="lcr-row">
        <PanelKey onPress={() => send({ type: "capture" })}>Apply {prompt}</PanelKey>
        <PanelKey onPress={() => send({ type: "cancel" })}>Cancel</PanelKey>
      </div>
    </div>;
  }
  if (sorting)
  {
    return <LcrLimits panel={panel} cancel={() => sort(false)} apply={command => { sort(false); send(command); }} />;
  }
  return <>
    <div className="lcr-keys">
      <PanelKey pressed={mode === "auto"} onPress={() => send({ type: "auto" })}>Ai</PanelKey>
      <PanelKey onPress={() => send({ type: "function" })}
        alternate={model ? { label: "series or parallel", press: toggle } : undefined}>ZLCR</PanelKey>
      <PanelKey disabled={mode === "dcr"} onPress={() => send({ type: "frequency" })}>Freq</PanelKey>
      <PanelKey disabled={!model} onPress={toggle}>S/P</PanelKey>
      <PanelKey disabled={!model} alternate={{ label: "limits", press: limit }}
        onPress={() => send({ type: "secondary" })}>D/Q/θ</PanelKey>
      <PanelKey onPress={() => send({ type: "esr" })}>ESR</PanelKey>
      <PanelKey disabled={!supportsDc} onPress={() => send({ type: "dcr" })}>DCR</PanelKey>
      <PanelKey pressed={hold !== "live"} disabled={hold === "waiting"} onPress={() => send({ type: "hold" })}>{hold === "live" ? "Hold" : "Next"}</PanelKey>
      <PanelKey pressed={!!recording} onPress={() => send({ type: "record" })}>Rec</PanelKey>
      <PanelKey pressed={panel.nullReference !== null} onPress={() => send({ type: "null" })}>Null</PanelKey>
      <PanelKey onPress={limit}>Limit</PanelKey>
      <PanelKey onPress={() => send({ type: "tolerance" })}>Tol</PanelKey>
      <PanelKey disabled={panel.display?.primary.type !== "number"} onPress={() => send({ type: "calibrate" })}>Cal</PanelKey>
    </div>
    {hold !== "live" && <PanelKey onPress={() => send({ type: "release" })}>Release Hold</PanelKey>}
    {recording && <PanelKey onPress={() => send({ type: "stopRecord" })}>Stop recording</PanelKey>}
    {panel.comparison && <PanelKey onPress={() => send({ type: "stopComparison" })}>Stop comparison</PanelKey>}
    <AngleThreshold profile={profile} send={send} />
    {defaults && <details className="lcr-setup">
      <summary>Function memory</summary>
      <dl className="lcr-memory">
        {(["impedance", "inductance", "capacitance", "resistance"] as const).map((key, index) =>
        {
          const choice = defaults[key];
          return <div key={key} aria-current={mode === key}>
            <dt>{"ZLCR"[index]}</dt><dd>{choice.model}</dd>
            <dd>{{ phase: "θ", dissipation: "D", quality: "Q" }[choice.secondary]}</dd>
          </div>;
        })}
      </dl>
      <small>ZLCR selects the function. S/P and D/Q/θ update its saved settings.</small>
    </details>}
  </>;
}
