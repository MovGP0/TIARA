import { Dial } from "./controls/Dial";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { benchPanel, useVoltagePorts, type PanelProps } from "./BenchPanel";
import { useBench } from "./useBench";
import { RFModulation } from "./RFModulation";
import { RFSweep } from "./RFSweep";
import "./rf-panel.css";

function Source({ sheet, prefs }: PanelProps<"rf">)
{
  const { port, channels } = useVoltagePorts(sheet, 1);
  const { panel, settings, change, send, error, retry, view } = useBench("rf", sheet, prefs, { type: "waveform" }, channels);
  const { frequencyHz, levelDbm, modulation, modulationEnabled, sweep } = settings;
  const enabled = !!panel?.enabled;
  const carrier = panel?.enabled ? panel.frequencyHz : frequencyHz;
  const activeLevel = enabled && sweep ? panel?.levelDbm ?? levelDbm : levelDbm;
  const power = 1e-3 * 10 ** (activeLevel / 10);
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
      <b>{Number(activeLevel.toPrecision(8))} dBm · {readingText(Math.sqrt(50 * power), "V")} RMS</b>
      <span>{enabled ? "RF on" : "RF off"} · {modulationEnabled ? modulation.toUpperCase() : "Unmodulated"}
        {sweep && " · Sweep"}{enabled && sweep && panel?.point && " · Point " + panel.point}</span>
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
    <RFModulation settings={settings} disabled={!panel} status={panel?.pulse} change={change}
      event={event => send({ event })} />
    <RFSweep settings={settings} disabled={!panel} point={enabled ? panel?.point : null} change={change} />
    {port(0, "RF out")}
  </>;
}

export const RFPanel = benchPanel("rf", "RF signal generator", "DSG815 · 1.5 GHz", Source);
