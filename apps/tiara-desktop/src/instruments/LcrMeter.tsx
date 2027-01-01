import { lcr_initial_profile, lcr_profile_changed } from "../wasm.ts";
import { useRef, useState } from "react";
import { useControlledInstrument } from "./InstrumentProvider";
import { useInstrumentPreferences } from "./useInstrumentPreferences";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { Rsx } from "./Rsx";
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
    send={(command: { stopped: boolean; reset: boolean }) => {
      if (command.reset) prefs.reset();
      stop(command.stopped);
    }}
    slots={{ live: <Live key={attempt} meter={meter} prefs={prefs} retry={() => retry(attempt + 1)} /> }} />;
}

function Live({ meter, prefs, retry }: { meter: SchematicMeter; prefs: Preferences; retry: () => void })
{
  const [initial] = useState<LcrProfile>(() =>
    JSON.parse(lcr_initial_profile(JSON.stringify(prefs.settings), !!meter.supportsDc)));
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
      if (lcr_profile_changed(JSON.stringify(saved.current), JSON.stringify(profile)))
      {
        saved.current = profile;
        prefs.save(() => profile);
      }
    }
    catch (why) { report(why instanceof Error ? why.message : String(why)); }
  }
  return <Rsx view="LcrMeter" snapshot={{ ...reading.panel, error, supportsDc: !!meter.supportsDc }} send={send} />;
}
