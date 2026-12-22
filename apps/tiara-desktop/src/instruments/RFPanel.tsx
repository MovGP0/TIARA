import { Dial } from "./controls/Dial";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { benchPanel, useVoltagePorts, type PanelProps } from "./BenchPanel";
import { useBench } from "./useBench";

function Source({ sheet, prefs }: PanelProps<"rf">)
{
  const { port, channels } = useVoltagePorts(sheet, 1);
  const { panel, settings, change, send, error, retry, view } = useBench("rf", sheet, prefs, { type: "waveform" }, channels);
  const { frequencyHz, levelDbm, modulation, modulationEnabled, sweep } = settings;
  const enabled = !!panel?.enabled;
  const carrier = panel?.enabled ? panel.frequencyHz : frequencyHz;
  const power = 1e-3 * 10 ** (levelDbm / 10);
  return <>
    <div className="bench-keys vi-summary">
      <Indicator state={!channels.length ? "disconnected" : enabled ? "live" : "stopped"} detail="50 Ω" />
      <PanelKey pressed={enabled} disabled={!panel || !channels.length && !enabled}
        onPress={() => send({ output: !enabled })}>RF output</PanelKey>
      <PanelKey disabled={!panel} onPress={() => send("sync")}>Restart</PanelKey>
      <PanelKey disabled={!panel} onPress={() => send("reset")}>Reset</PanelKey>
    </div>
    <div className="vi-screen">
      <output>{carrier === null ? "Frequency unavailable" : readingText(carrier, "Hz")}</output>
      <b>{levelDbm} dBm · {readingText(Math.sqrt(50 * power), "V")} RMS</b>
      <span>{enabled ? "RF on" : "RF off"} · {modulationEnabled ? modulation.toUpperCase() : "Unmodulated"}
        {sweep && " · Sweep"}</span>
      <small>Carrier setpoint into a matched 50 Ω load</small>
    </div>
    {error && <span role="alert">{error}</span>}
    {view.state === "error" && <PanelKey onPress={retry}>Retry</PanelKey>}
    <div className="bench-fields">
      <Dial label="Carrier" unit="Hz" min={9e3} max={1.5e9} value={frequencyHz} disabled={!panel}
        logarithmic coarse={2} fine={1.01} onChange={frequencyHz => change({ frequencyHz })} />
      <Dial label="Level (dBm)" unit="" min={-110} max={20} value={levelDbm}
        disabled={!panel} coarse={1} fine={0.1} onChange={levelDbm => change({ levelDbm })} />
    </div>
    <div className="bench-keys">
      <PanelKey disabled={!panel} pressed={modulationEnabled}
        onPress={() => change({ modulationEnabled: !modulationEnabled })}>Modulation</PanelKey>
      {(["am", "fm", "pm", "pulse"] as const).map(kind =>
        <PanelKey key={kind} disabled={!panel} pressed={kind === modulation}
          onPress={() => change({ modulation: kind })}>{kind.toUpperCase()}</PanelKey>)}
    </div>
    <div className="bench-fields">
      <Dial label="Modulation rate" unit="Hz" min={1} max={1e6} value={settings.modulationHz} disabled={!panel}
        logarithmic coarse={2} fine={1.01} onChange={modulationHz => change({ modulationHz })} />
      {modulation === "am" && <Dial label="Depth (%)" unit="" min={0} max={100} value={settings.depthPercent}
        disabled={!panel} coarse={5} fine={0.1} onChange={depthPercent => change({ depthPercent })} />}
      {modulation === "fm" && <Dial label="Deviation" unit="Hz" min={0} max={1e8} value={settings.deviationHz}
        disabled={!panel} coarse={1000} fine={1} onChange={deviationHz => change({ deviationHz })} />}
      {modulation === "pm" && <Dial label="Deviation (°)" unit="" min={0} max={360} value={settings.phaseDegrees}
        disabled={!panel} coarse={5} fine={0.1} onChange={phaseDegrees => change({ phaseDegrees })} />}
    </div>
    <div className="bench-keys">
      <PanelKey disabled={!panel} pressed={sweep} onPress={() => change({ sweep: !sweep })}>Sweep</PanelKey>
      <small>Linear, one pass. Restart returns to the carrier.</small>
    </div>
    {sweep && <div className="bench-fields">
      <Dial label="Stop frequency" unit="Hz" min={9e3} max={1.5e9} value={settings.stopHz} disabled={!panel}
        logarithmic coarse={2} fine={1.01} onChange={stopHz => change({ stopHz })} />
      <Dial label="Sweep time" unit="s" min={1e-6} max={500} value={settings.sweepSeconds} disabled={!panel}
        logarithmic coarse={2} fine={1.01} onChange={sweepSeconds => change({ sweepSeconds })} />
    </div>}
    {port(0, "RF out")}
  </>;
}

export const RFPanel = benchPanel("rf", "RF signal generator", "1.5 GHz", Source);
