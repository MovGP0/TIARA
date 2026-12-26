import { Dial } from "./controls/Dial";
import { PanelKey } from "./controls/PanelControls";
import { RFTrain } from "./RFTrain";
import type { RFAnalog, RFEvent, RFPulse, RFPulseStatus, RFSettings, RFWave } from "./rfTypes";

interface ModProps
{
  settings: RFSettings;
  disabled: boolean;
  status?: RFPulseStatus | null;
  event: (event: RFEvent) => void;
  change: (patch: Partial<RFSettings>) => void;
}

const pulseDefaults: RFPulse = { external: false, periodSeconds: 100e-6, widthSeconds: 50e-6, trigger: "auto",
  delaySeconds: 10e-9, inverse: false, output: false };

function PulseControls({ settings, disabled, status, event, change }: ModProps)
{
  const pulse = settings.pulse ?? pulseDefaults;
  const { external, output, trigger, inverse } = pulse;
  const update = (patch: Partial<RFPulse>) => change({ pulse: { ...pulse, ...patch } });
  const locked = disabled || external;
  const singleLocked = locked || !!settings.train?.enabled;
  const inactive = disabled || !settings.modulationEnabled;
  return <section className="rf-group" aria-label="Pulse modulation">
    <div className="bench-keys">
      <label>Pulse source <select disabled={disabled} value={external ? "external" : "internal"}
        onChange={e => update({ external: e.target.value === "external" })}>
        <option value="internal">Internal</option><option value="external">External</option>
      </select></label>
      <label>Trigger mode <select disabled={locked} value={trigger} onChange={e => update({ trigger: e.target.value as RFPulse["trigger"] })}>
        <option value="auto">Auto</option><option value="external">Ext Trig</option><option value="gate">Ext Gate</option>
        <option value="key">Key</option><option value="bus">Bus</option>
      </select></label>
      <PanelKey disabled={locked} pressed={!external && output} onPress={() => update({ output: !output })}>Pulse out</PanelKey>
    </div>
    <RFTrain train={settings.train} disabled={locked} change={train => change({ train })} />
    <div className="bench-fields">
      <Dial label="Period" value={pulse.periodSeconds} min={40e-9} max={170} disabled={singleLocked}
        logarithmic unit="s" coarse={2} fine={1.01} onChange={periodSeconds => update({ periodSeconds })} />
      <Dial label="Width" value={pulse.widthSeconds} min={10e-9} max={Number((pulse.periodSeconds - 10e-9).toPrecision(14))}
        disabled={singleLocked} logarithmic unit="s" coarse={2} fine={1.01} onChange={widthSeconds => update({ widthSeconds })} />
    </div>
    {!external && (trigger === "external" || trigger === "gate") && <div className="bench-fields">
      {trigger === "external" && <Dial label="Trigger delay" disabled={disabled} min={10e-9} max={170} value={pulse.delaySeconds}
        logarithmic unit="s" coarse={2} fine={1.01} onChange={delaySeconds => update({ delaySeconds })} />}
      <label>{trigger === "gate" ? "Gate polarity" : "Trigger slope"} <select disabled={disabled}
        value={inverse ? "inverse" : "normal"} onChange={e => update({ inverse: e.target.value === "inverse" })}>
        <option value="normal">{trigger === "gate" ? "Normal" : "Rising"}</option>
        <option value="inverse">{trigger === "gate" ? "Inverse" : "Falling"}</option>
      </select></label>
    </div>}
    <div className="bench-keys">
      {external ? <PanelKey disabled={inactive} pressed={!!status?.pulseIn}
        onPress={() => event({ pulseIn: !status?.pulseIn })}>Pulse in</PanelKey>
        : trigger === "gate" || trigger === "external" ? <PanelKey disabled={inactive} pressed={!!status?.triggerIn}
          onPress={() => event({ triggerIn: !status?.triggerIn })}>Trigger in</PanelKey>
        : (trigger === "key" || trigger === "bus") && <PanelKey disabled={inactive}
          onPress={() => event(trigger)}>{trigger === "key" ? "Key trigger" : "Bus trigger"}</PanelKey>}
      <small>Simulated TTL · Gate {status?.gate ? "high" : "low"}
        {!external && output && " · Pulse out " + (status?.output ? "high" : "low")}</small>
    </div>
    {!external && !settings.train?.enabled && <small>{Number((100 * pulse.widthSeconds / pulse.periodSeconds).toPrecision(6))}% duty · Minimum width and off time 10 ns</small>}
  </section>;
}

export function RFModulation(props: ModProps)
{
  const { settings, change, disabled } = props;
  if (settings.modulation === "pulse") { return <PulseControls {...props} />; }
  const analog: RFAnalog = settings.analog ?? { waveform: "sine", external: null };
  const { waveform, external } = analog;
  const update = (patch: Partial<NonNullable<RFAnalog["external"]>>) =>
    external && change({ analog: { ...analog, external: { ...external, ...patch } } });
  return <section className="rf-group" aria-label="Analog modulation">
    <div className="bench-keys">
      <label>Modulation source <select disabled={disabled} value={external ? "external" : "internal"}
        onChange={e => change({ analog: { ...analog, external: e.target.value === "internal" ? null :
          { waveform: "sine", frequencyHz: 1000, voltsPp: 0.5, offsetVolts: 0, coupling: "ac" } } })}>
        <option value="internal">Internal</option><option value="external">External</option>
      </select></label>
      <label>Internal wave <select value={waveform} disabled={disabled || !!external}
        onChange={e => change({ analog: { ...analog, waveform: e.target.value as RFWave },
          modulationHz: e.target.value === "square" ? Math.min(20e3, settings.modulationHz) : settings.modulationHz })}>
        <option value="sine">Sine</option><option value="square">Square</option>
      </select></label>
    </div>
    <div className="bench-fields">
      <Dial label="Modulation rate" unit="Hz" min={10} max={waveform === "sine" ? 100e3 : 20e3}
        value={settings.modulationHz} disabled={disabled || !!external}
        logarithmic coarse={2} fine={1.01} onChange={modulationHz => change({ modulationHz })} />
      {settings.modulation === "am" && <Dial label="Depth (%)" unit="" min={0} max={100} value={settings.depthPercent}
        disabled={disabled} coarse={5} fine={0.1} onChange={depthPercent => change({ depthPercent })} />}
      {settings.modulation === "fm" && <Dial label="Deviation" unit="Hz" min={0} max={1e8} value={settings.deviationHz}
        disabled={disabled} coarse={1000} fine={1} onChange={deviationHz => change({ deviationHz })} />}
      {settings.modulation === "pm" && <Dial label="Deviation (°)" unit="" min={0} max={360} value={settings.phaseDegrees}
        disabled={disabled} coarse={5} fine={0.1} onChange={phaseDegrees => change({ phaseDegrees })} />}
    </div>
    {external && <>
      <div className="bench-keys">
        <strong>Simulated EXT MOD</strong>
        <label>Input wave <select disabled={disabled} value={external.waveform}
          onChange={e => update({ waveform: e.target.value as RFWave })}>
          <option value="sine">Sine</option><option value="square">Square</option>
        </select></label>
        <label>Coupling <select disabled={disabled} value={external.coupling}
          onChange={e => update({ coupling: e.target.value === "ac" ? "ac" : "dc" })}>
          <option value="ac">AC</option><option value="dc">DC</option>
        </select></label>
      </div>
      <div className="bench-fields">
        <Dial label="Input rate" unit="Hz" min={1} max={1e6} disabled={disabled} value={external.frequencyHz}
          logarithmic coarse={2} fine={1.01} onChange={frequencyHz => update({ frequencyHz })} />
        <Dial label="Input peak-to-peak" unit="V" min={0} max={1} disabled={disabled} value={external.voltsPp}
          coarse={0.1} fine={0.01} onChange={voltsPp => update({ voltsPp })} />
        <Dial label="Input bias" unit="V" min={-0.5} max={0.5} disabled={disabled} value={external.offsetVolts}
          coarse={0.1} fine={0.01} onChange={offsetVolts => update({ offsetVolts })} />
        <small>1 Vpp for full scale. Keep the input within ±0.5 V. AC coupling removes bias.</small>
      </div>
    </>}
  </section>;
}
