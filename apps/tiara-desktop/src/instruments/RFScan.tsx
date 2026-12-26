import { PanelKey } from "./controls/PanelControls";
import type { RFScanEvent, RFScanSettings, RFScanStatus } from "./rfTypes";

const initial: RFScanSettings = { mode: "once", sweep: "auto", point: "auto", falling: false };
const stateText = {
  idle: "Enable RF output to run the sweep.",
  single: "Press Single to arm the sweep.",
  sweep: "Waiting for sweep trigger",
  point: "Waiting for point trigger",
  running: "Sweeping",
  complete: "Sweep complete · holding final carrier",
};

export function RFScan({ settings = initial, status, discrete, disabled, change, event }: {
  settings?: RFScanSettings; status?: RFScanStatus | null; discrete: boolean; disabled: boolean;
  change: (next: RFScanSettings) => void; event: (event: RFScanEvent) => void;
})
{
  const phase = status?.phase ?? "idle";
  const waiting = phase === "sweep" || phase === "point" ? settings[phase] : null;
  const external = settings.sweep === "external" || settings.point === "external";
  const inactive = disabled || phase === "idle";
  const trigger = (stage: "sweep" | "point", label: string) =>
    <label>{label}<select disabled={disabled || (stage === "point" && !discrete)} value={settings[stage]}
      onChange={e => change({ ...settings, [stage]: e.target.value as RFScanSettings["point"] })}>
      <option value="auto">Auto</option><option value="key">Key</option>
      <option value="bus">Bus</option><option value="external">External</option>
    </select></label>;

  return <>
    <div className="bench-keys">
      <label>Sweep mode<select disabled={disabled} value={settings.mode}
        onChange={e => change({ ...settings, mode: e.target.value as RFScanSettings["mode"] })}>
        <option value="once">Once on enable</option>
        <option value="continuous">Continuous</option>
        <option value="single">Single</option>
      </select></label>
      {trigger("sweep", "Sweep trigger")}
      {trigger("point", "Point trigger")}
      {external && <label>Trigger edge<select disabled={disabled} value={settings.falling ? "falling" : "rising"}
        onChange={e => change({ ...settings, falling: e.target.value === "falling" })}>
        <option value="rising">Rising</option><option value="falling">Falling</option>
      </select></label>}
    </div>
    <div className="bench-keys">
      <PanelKey disabled={inactive} onPress={() => event("single")}>Single</PanelKey>
      <PanelKey disabled={inactive} onPress={() => event("reset")}>Reset sweep</PanelKey>
      {(settings.sweep === "key" || settings.point === "key") &&
        <PanelKey disabled={inactive || waiting !== "key"} onPress={() => event("key")}>Key Trig</PanelKey>}
      {(settings.sweep === "bus" || settings.point === "bus") &&
        <PanelKey disabled={inactive || waiting !== "bus"} onPress={() => event("bus")}>Bus *TRG</PanelKey>}
      {external && <PanelKey disabled={inactive || waiting !== "external"}
        onPress={() => event(settings.falling ? "falling" : "rising")}>
        {settings.falling ? "Simulate falling edge" : "Simulate rising edge"}
      </PanelKey>}
    </div>
    <strong role="status">{stateText[phase]}{status?.cycle ? " · Pass " + status.cycle : ""}</strong>
    <small>{!discrete ? "Select Step or List to trigger individual points." :
      settings.point !== "auto" ? "Each point trigger selects one row and holds it until the next event." :
      "Automatic points use the programmed dwell times."}</small>
  </>;
}
