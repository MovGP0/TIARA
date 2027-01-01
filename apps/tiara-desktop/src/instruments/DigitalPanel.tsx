import type { Snapshot } from "../types";
import { useInstrumentPreferences } from "./useInstrumentPreferences";
import type { Preferences } from "./useBench";
import { InstrumentPanel } from "./controls/InstrumentPanel";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { PatternGenerator } from "./pattern_generator/PatternGenerator";
import { LogicAnalyzer } from "./logic_analyzer/LogicAnalyzer";
import "./digital-panel.css";

export function DigitalPanel({ sheet, focusRequest, onClose, device }: {
  sheet: Snapshot; focusRequest: object; onClose: () => void; device: "pattern" | "analyzer";
})
{
  const prefs = useInstrumentPreferences(device, 1);
  const pattern = device === "pattern";
  const name = pattern ? "Digital signal generator" : "Logic analyzer";
  return <div className="digital-window" data-device={device}>
    <InstrumentPanel name={name} label={"Simulated " + name.toLowerCase()} model="16 CH · Simulated"
      closeLabel={"Close " + name.toLowerCase()} onClose={onClose} dismissOnEscape focusRequest={focusRequest} collapsible>
      {prefs.state === "loading" ? <Indicator state="connecting" /> : prefs.state === "error" ?
        <><Indicator state="error" detail={prefs.message} /><PanelKey onPress={prefs.reload}>Reload</PanelKey></> :
        pattern ? <PatternGenerator sheet={sheet} prefs={prefs as Preferences<"pattern">} /> :
          <LogicAnalyzer sheet={sheet} prefs={prefs as Preferences<"analyzer">} />}
    </InstrumentPanel>
  </div>;
}
