import type { Snapshot } from "../types";
import type { Preferences } from "./useBench";
import { InstrumentWindow } from "./controls/InstrumentPanel";
import { PatternGenerator } from "./pattern_generator/PatternGenerator";
import { LogicAnalyzer } from "./logic_analyzer/LogicAnalyzer";
import "./digital-panel.css";

export function DigitalPanel({ sheet, focusRequest, onClose, device }: {
  sheet: Snapshot; focusRequest: object; onClose: () => void; device: "pattern" | "analyzer";
})
{
  const pattern = device === "pattern";
  const name = pattern ? "Digital signal generator" : "Logic analyzer";
  return <InstrumentWindow frame="digital-window" device={device} name={name} model="16 CH" focusRequest={focusRequest} onClose={onClose}>
    {prefs => pattern ? <PatternGenerator sheet={sheet} prefs={prefs as Preferences<"pattern">} /> :
      <LogicAnalyzer sheet={sheet} prefs={prefs as Preferences<"analyzer">} />}
  </InstrumentWindow>;
}
