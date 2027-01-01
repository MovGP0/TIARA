import { useRef, useState } from "react";
import { useControlledInstrument } from "./InstrumentProvider";
import { useInstrumentPreferences } from "./useInstrumentPreferences";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { AngleThreshold } from "./LcrFormat";
import { Rsx } from "./Rsx";
import { readout } from "./LcrDisplay";
import { LcrLimits } from "./LcrLimits";
import type { LcrControl } from "./lcrTypes";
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
  return <Rsx view="LcrSession" snapshot={{ stopped, saving: prefs.state === "saving" }}
    send={(command: "Toggle" | "Reset") => {
      if (command === "Reset") { prefs.reset(); stop(true); } else { stop(!stopped); }
    }}
    slots={{ live: <Live key={attempt} meter={meter} prefs={prefs} retry={() => retry(attempt + 1)} /> }} />;
}

function Live({ meter, prefs, retry }: { meter: SchematicMeter; prefs: Preferences; retry: () => void })
{
  const [initial] = useState(() => meter.supportsDc || prefs.settings.settings.function !== "dcr" ? prefs.settings :
    { ...prefs.settings, settings: { ...prefs.settings.settings, function: "auto" as const } });
  const [sorting, sort] = useState(false);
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
  const panel = reading.panel;
  const { profile, hold, prompt } = panel;
  const { defaults, representation, angle } = profile;
  const mode = profile.settings.function;
  const memory = defaults ? (["impedance", "inductance", "capacitance", "resistance"] as const).map((name, i) => ({
    name: "ZLCR"[i], current: mode === name, model: defaults[name].model,
    secondary: { phase: "θ", dissipation: "D", quality: "Q" }[defaults[name].secondary],
  })) : [];
  return <Rsx view="LcrMeter" snapshot={{
    ...readout(panel), representation, angle, error, prompt, sorting, automatic: mode === "auto", dcr: mode === "dcr",
    model: !["auto", "esr", "dcr"].includes(mode), supportsDc: !!meter.supportsDc, frozen: hold !== "live",
    waiting: hold === "waiting", recording: !!panel.recording, zero: panel.nullReference !== null,
    calibratedReading: panel.display?.primary.type === "number", comparing: !!panel.comparison, memory,
  }} send={(command: LcrControl | { type: "limits" }) => command.type === "limits" ? sort(true) : void send(command)}
    slots={{
      threshold: <AngleThreshold profile={profile} send={send} />,
      limits: <LcrLimits panel={panel} cancel={() => sort(false)} apply={command => { sort(false); void send(command); }} />,
    }} />;
}
