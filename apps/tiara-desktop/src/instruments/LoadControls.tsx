import { Dial } from "./controls/Dial";
import { PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import { Protection } from "./PowerControls";
import { LoadField, rangeFor } from "./LoadField";
import { continuous, initialList, ListEditor, ProgramReadout, TriggerMenu } from "./LoadProgram";
import { diagnostic, DiagnosticStatus, LoadDiagnostics } from "./LoadDiagnostics";
import type { LoadProgram, LoadTest, TriggerSource } from "./loadTypes";
import type { LoadSettings, Power } from "./powerTypes";
import "./load.css";

type Props = {
  settings: LoadSettings; panel?: Power; connected: boolean; trigger: (source: TriggerSource) => void;
  change: (patch: Partial<LoadSettings>) => void;
};
const tests = { ocp: "OCP test", opp: "OPP test", battery: "Battery discharge", charger: "CC + CV charger", factory: "Factory test" };

function StaticLevel({ settings: s, disabled, change }: Pick<Props, "settings" | "change"> & { disabled: boolean })
{
  const { unit, min, max } = rangeFor(s);
  const props = { unit, min, max, disabled, fine: 0.01, coarse: 1 };
  switch (s.mode)
  {
    case "cc": return <>
      <Dial {...props} label="Current" value={s.amperes} coarse={0.1} fine={0.001} onChange={amperes => change({ amperes })} />
      <div className="load-cutoff">
        <label><input type="checkbox" checked={s.staticSlew != null}
          onChange={event => change({ staticSlew: event.target.checked ? s.slewAmperesPerSecond : null })} />Static slew</label>
        {s.staticSlew != null ? <LoadField compact label="Static slew rate" unit="A/s" min={1000} max={2500000}
          value={s.staticSlew} change={staticSlew => change({ staticSlew })} /> : <small>Immediate</small>}
      </div>
    </>;
    case "cv": return <Dial {...props} label="Voltage" value={s.volts} onChange={volts => change({ volts })} />;
    case "cp": return <Dial {...props} label="Power" value={s.watts} onChange={watts => change({ watts })} />;
    case "cr": return <Dial {...props} label="Resistance" value={s.ohms} logarithmic coarse={2} fine={1.05}
      onChange={ohms => change({ ohms })} />;
  }
}

function DynamicLevels({ settings: s, change }: Pick<Props, "settings" | "change">)
{
  const program = s.program ?? continuous;
  const { kind } = program;
  const { max } = rangeFor(s);
  return <>
    <div className="load-grid">
      <label>Transient<select value={kind}
        onChange={event => change({ program: { ...program, kind: event.target.value as LoadProgram["kind"] } })}>
        <option value="continuous">Continuous</option><option value="pulsed">Pulsed</option><option value="toggled">Toggled</option>
      </select></label>
      {kind !== "continuous" && <TriggerMenu program={program} change={program => change({ program })} />}
    </div>
    <div className="load-grid">
      <LoadField label="Low current" unit="A" min={0} max={s.highAmperes} value={s.amperes}
        change={amperes => change({ amperes })} />
      <LoadField label="High current" unit="A" min={s.amperes} max={max} value={s.highAmperes}
        change={highAmperes => change({ highAmperes })} />
      {kind === "continuous" && <LoadField label="Low time" unit="s" min={1e-6} max={500}
        value={s.lowSeconds} change={lowSeconds => change({ lowSeconds })} />}
      {kind !== "toggled" && <LoadField label={kind === "pulsed" ? "Pulse width" : "High time"} unit="s"
        min={1e-6} max={500} value={s.highSeconds} change={highSeconds => change({ highSeconds })} />}
    </div>
    <div className="load-grid">
      <LoadField label="Slew rate" unit="A/s" min={1000} max={2500000} value={s.slewAmperesPerSecond}
        change={slewAmperesPerSecond => change({ slewAmperesPerSecond })} />
      <div className="load-cutoff">
        <label><input type="checkbox" checked={program.fallAmperesPerSecond != null}
          onChange={event => change({ program: { ...program,
            fallAmperesPerSecond: event.target.checked ? s.slewAmperesPerSecond : null } })} />Separate fall</label>
        {program.fallAmperesPerSecond != null ? <LoadField compact label="Falling slew rate" unit="A/s" min={1000}
          max={2500000} value={program.fallAmperesPerSecond}
          change={fallAmperesPerSecond => change({ program: { ...program, fallAmperesPerSecond } })} /> : <small>Same as rise</small>}
      </div>
    </div>
    <small>Starts at B (low). Slew rate sets the rise to A (high).
      {kind === "pulsed" && " Each trigger pulses A then returns to B."}
      {kind === "toggled" && " Each trigger switches levels."}</small>
  </>;
}

export function LoadControls({ settings: s, panel, connected, change, trigger }: Props)
{
  const { mode, dynamic, test } = s;
  const enabled = !!panel?.enabled[0];
  const program = s.program ?? continuous;
  const list = program.list;
  const { min, max, unit, labels } = rangeFor(s);
  const setpoint = { cc: s.amperes, cv: s.volts, cr: s.ohms, cp: s.watts }[mode];
  const restoreAuto = (test || list) && (setpoint < min || setpoint > max);
  const exitRange = restoreAuto ? { range: "auto" as const } : {};
  const activeMode = test?.kind === "charger" && panel?.test?.phase === "cv" ? "cv" : mode;
  const locked = !panel || panel.short || (enabled && !!(dynamic || list || test));
  const gated = test ? test.kind !== "charger" && test.kind !== "factory" : !dynamic && !list && (mode === "cc" || mode === "cr");
  function chooseTest(kind: LoadTest["kind"] | "")
  {
    if (!kind) { change({ test: null, ...exitRange }); return; }
    change({ mode: kind === "opp" ? "cp" : "cc", test: diagnostic(kind) });
  }
  return <fieldset disabled={!panel || !!panel.short} className="load-controls">
    {panel?.short && <div className="load-status" data-failure="true" role="status">
      <b>SHORT · 44 A ceiling</b><span>Release Short to return to {mode.toUpperCase()}</span>
    </div>}
    {(dynamic || list) && <ProgramReadout settings={s} status={panel?.program} enabled={enabled} trigger={trigger}
      canStart={connected && !panel?.readings[0]?.trip} />}
    {test && <DiagnosticStatus test={test} status={panel?.test} />}
    <div className="power-keys">
      {(["cc", "cv", "cr", "cp"] as const).map(key =>
        <PanelKey key={key} pressed={activeMode === key} disabled={!!test || !!list || dynamic}
          onPress={() => change({ mode: key })}>{key.toUpperCase()}</PanelKey>)}
      <PanelKey disabled={mode !== "cc" || enabled || !!test || !!list} pressed={dynamic}
        onPress={() => change({ dynamic: !dynamic, program })}>Dynamic</PanelKey>
      <PanelKey disabled={enabled || dynamic || !!test} pressed={!!list}
        onPress={() => change({ program: { ...program, list: list ? null : initialList(s) }, ...exitRange })}>List</PanelKey>
    </div>
    {restoreAuto && <small>Returning to static {mode.toUpperCase()} restores Auto range for {readingText(setpoint, unit)}.</small>}
    <fieldset disabled={enabled}>
      <div className="load-grid">
        {mode !== "cp" && <label>Range<select value={s.range ?? "auto"}
          onChange={event => change({ range: event.target.value as LoadSettings["range"] })}>
          <option value="auto">Auto</option>
          <option value="low">Low · {labels[0]}</option><option value="high">High · {labels[1]}</option>
        </select></label>}
        {list ? <TriggerMenu program={program} change={program => change({ program })} /> :
          !dynamic && <label>Source test<select value={test?.kind ?? ""}
            onChange={event => chooseTest(event.target.value as LoadTest["kind"] | "")}>
            <option value="">None</option>
            {Object.entries(tests).map(([id, name]) => <option key={id} value={id}>{name}</option>)}
          </select></label>}
      </div>
      {list ? <ListEditor settings={s} list={list} change={list => change({ program: { ...program, list } })} /> :
        dynamic ? <DynamicLevels settings={s} change={change} /> :
        test && <LoadDiagnostics key={test.kind} test={test} max={max}
          change={test => change(test.kind === "factory" ? { test, mode: test.mode } : { test })} />}
    </fieldset>
    {!dynamic && !list && !test && <div className="power-fields">
      <StaticLevel key={mode} settings={s} disabled={!panel || !!panel.short} change={change} />
    </div>}
    {gated && <fieldset disabled={enabled}>
      <div className="load-grid">
        <LoadField label="Start voltage (Von)" unit="V" min={0} max={150} value={s.vonVolts ?? 0}
          change={vonVolts => change({ vonVolts })} />
        <label className="load-check"><input type="checkbox" checked={s.vonLatch ?? false} disabled={!s.vonVolts}
          onChange={event => change({ vonLatch: event.target.checked })} />Von latch</label>
      </div>
      {panel?.readings[0]?.state === "armed" && <small>Input armed · waiting for start voltage</small>}
    </fieldset>}
    <fieldset className="load-protection" disabled={locked}>
      <span>Load protection</span>
      <Protection label="OVP" unit="V" value={s.ovpVolts} min={1e-6} max={150}
        disabled={locked} change={ovpVolts => change({ ovpVolts })} />
      <Protection label="OCP" unit="A" value={s.ocpAmperes} min={1e-6} max={40}
        disabled={locked} change={ocpAmperes => change({ ocpAmperes })} />
      <Protection label="OPP" unit="W" value={s.oppWatts} min={1e-6} max={200}
        disabled={locked} change={oppWatts => change({ oppWatts })} />
    </fieldset>
  </fieldset>;
}
