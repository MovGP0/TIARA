import { Dial } from "./controls/Dial";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { benchPanel, useVoltagePorts, type PanelProps } from "./BenchPanel";
import { useBench } from "./useBench";
import { RFModulation } from "./RFModulation";
import { RFSweep } from "./RFSweep";
import { RFLevel, nominalText } from "./RFLevel";
import { useUnit } from "./DeviceContext";
import "./rf-panel.css";

function Source({ sheet, prefs }: PanelProps<"rf">)
{
  const legacy = useUnit()?.part.pins.length === 2;
  const { port, channels } = useVoltagePorts(sheet, legacy ? 1 : 2);
  const rfWired = channels.some(c => c.number === 1);
  const lfWired = channels.some(c => c.number === 2);
  const { panel, settings, change, send, error, retry, view } = useBench("rf", sheet, prefs, { type: "waveform" }, channels);
  const { frequencyHz, levelDbm, modulation, modulationEnabled, sweep } = settings;
  const enabled = !!panel?.enabled;
  const lfEnabled = !!panel?.lfEnabled;
  const lf = settings.lf ?? { waveform: "sine", frequencyHz: 1000, volts: 1 };
  const carrier = panel?.enabled ? panel.frequencyHz : frequencyHz;
  const activeLevel = enabled && sweep ? panel?.levelDbm ?? levelDbm : levelDbm;
  const power = 1e-3 * 10 ** (activeLevel / 10);
  return <>
    <div className="bench-keys vi-summary">
      <Indicator state={!channels.length ? "disconnected" : enabled || lfEnabled ? "live" : "stopped"} detail="50 Ω" />
      <PanelKey pressed={enabled} disabled={!panel || !rfWired && !enabled}
        onPress={() => send({ output: !enabled })}>RF output</PanelKey>
      <PanelKey disabled={!panel} onPress={() => send("sync")}>Restart</PanelKey>
      <PanelKey disabled={!panel} onPress={() => send("reset")}>Reset</PanelKey>
    </div>
    <div className="vi-screen">
      <output>{carrier === null ? "Frequency unavailable" : readingText(carrier, "Hz")}</output>
      <b>{nominalText(settings.level, activeLevel)} · {readingText(Math.sqrt(50 * power), "V")} RMS</b>
      <span>{enabled ? "RF on" : "RF off"} · {modulationEnabled ? modulation.toUpperCase() : "Unmodulated"}
        {settings.level?.enabled && " · UF"}{sweep && " · Sweep"}{enabled && sweep && panel?.point && " · Point " + panel.point}</span>
      <small>Carrier setpoint into a matched 50 Ω load</small>
    </div>
    {error && <span role="alert">{error}</span>}
    {view.state === "error" && <PanelKey onPress={retry}>Retry</PanelKey>}
    <div className="bench-fields">
      <Dial label="Carrier" unit="Hz" min={9e3} max={1.5e9} value={frequencyHz} disabled={!panel}
        logarithmic coarse={2} fine={1.01} onChange={frequencyHz => change({ frequencyHz })} />
      <RFLevel settings={settings} disabled={!panel} change={change} />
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
    <RFSweep settings={settings} disabled={!panel} point={enabled ? panel?.point : null} change={change}
      scan={panel?.scan} event={scan => send({ scan })} />
    {port(0, "RF out", false)}
    {legacy ? <small>Place a new RF generator for LF terminals.</small> :
      <section className="rf-group" aria-label="Low frequency output">
        <div className="bench-keys">
          <PanelKey pressed={lfEnabled} disabled={!panel || !lfWired && !lfEnabled}
            onPress={() => send({ lfOutput: !lfEnabled })}>LF output</PanelKey>
          {(["sine", "square"] as const).map(waveform =>
            <PanelKey key={waveform} disabled={!panel} pressed={lf.waveform === waveform}
              onPress={() => change({ lf: { ...lf, waveform } })}>LF {waveform}</PanelKey>)}
        </div>
        <div className="bench-fields">
          <Dial label="LF frequency" unit="Hz" min={0} max={lf.waveform === "sine" ? 200000 : 20000}
            value={lf.frequencyHz} disabled={!panel} coarse={100} fine={1}
            onChange={frequencyHz => change({ lf: { ...lf, frequencyHz } })} />
          <Dial label={lf.frequencyHz === 0 ? "LF DC" : "LF peak"} unit="V" min={lf.frequencyHz === 0 ? -3 : 0}
            max={3} value={lf.volts} disabled={!panel} coarse={0.1} fine={0.01}
            onChange={volts => change({ lf: { ...lf, volts } })} />
        </div>
        <small>50 Ω load · Sine to 200 kHz · Square to 20 kHz · 0 Hz for signed DC</small>
        {port(1, "LF out", false, "LF return")}
      </section>}
  </>;
}

export const RFPanel = benchPanel("rf", "RF signal generator", "DSG815 · 1.5 GHz", Source);
