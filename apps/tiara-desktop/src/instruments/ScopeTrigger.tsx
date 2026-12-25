import { PanelKey } from "./controls/PanelControls";
import { Channel, Choice, NumberField } from "./ScopeTriggerFields";
import { ScopeBus } from "./ScopeBus";
import { rates, lines, newCondition, type Trigger, type Condition, type Timing } from "./scopeTrigger";
import type { Scope, ScopeSettings, ScopeControl } from "./scopeTypes";

export { ScopeDecodeOverlay } from "./ScopeBus";

function Limits({ timing, time, set, outside }: {
  timing: Timing; time: number; set: (timing: Timing) => void; outside: boolean;
})
{
  const { lower, upper } = timing;
  return <>
    <Choice label="Time comparison" value={timing.test} options={outside ? ["less","greater","inside","outside"] : ["less","greater","inside"]}
      set={test => set({ test, ...(test !== "greater" && { upper: upper ?? time*2 }),
        ...(test !== "less" && { lower: lower ?? Math.min(time, (upper ?? time)/2) }) })} />
    <div className="scope-bank">
      {lower != null && <NumberField label="Lower (s)" value={lower} min={1e-12} max={10}
        set={lower => set({ ...timing, lower })} />}
      {upper != null && <NumberField label="Upper (s)" value={upper} min={1e-12} max={10}
        set={upper => set({ ...timing, upper })} />}
    </div>
  </>;
}

export function ScopeTrigger({ settings, scope, change, send }: {
  settings: ScopeSettings; scope?: Scope; change: (settings: ScopeSettings) => void; send: (command: ScopeControl) => void;
})
{
  const trigger = settings.trigger;
  const c: Condition = trigger.condition ?? { kind: "edge" };
  const time = Math.min(5, Math.max(1e-9, settings.secondsPerDiv));
  const edit = (values: Partial<Trigger>) => change({ ...settings, trigger: { ...trigger, ...values } });
  const put = (condition: Condition) => edit({ condition });
  const ch = trigger.source;
  const units = (i: number) => settings.channels[i]?.unit ?? "V";
  const range = scope?.capture?.sourceRanges?.[ch];
  const pattern = c.kind === "pattern";
  const paired = c.kind === "delay" || c.kind === "setupHold";
  const showEdge = !pattern && (c.kind !== "bus" || c.on.event === "observe");
  const either = ["edge","timeout","window","bus"].includes(c.kind);
  const bipolar = ["pulse","runt","video"].includes(c.kind);
  if (settings.acquisition?.mode === "roll") { return <small>Switch out of Roll to arm the trigger.</small>; }
  return <div className="scope-tool">
    <div className="scope-bank">
      <Choice label="Trigger type" value={c.kind}
        options={["edge","pulse","slope","video","pattern","timeout","runt","window","delay","setupHold","nth","bus"]}
        set={kind => edit({ condition: newCondition(kind,ch,time), slope: kind === "video" ? "falling" : "rising" })} />
      <Choice label="Sweep" value={trigger.auto ? "auto" : "normal"} options={["auto","normal"]}
        set={v => edit({ auto: v === "auto" })} />
    </div>
    <div className="scope-row">
      <PanelKey disabled={!scope || scope.mode === "stop"} onPress={() => send("force")}>Force trigger</PanelKey>
      <label><input type="checkbox" checked={!!trigger.noiseReject} onChange={e => edit({ noiseReject: e.target.checked })} />Noise reject</label>
    </div>
    <div className="scope-bank">
      <NumberField label="Holdoff (s)" min={8e-9} max={10} value={trigger.holdoffSeconds ?? 8e-9}
        set={holdoffSeconds => edit({ holdoffSeconds })} />
      {c.kind === "edge" && <Choice label="Trigger coupling" value={trigger.coupling ?? "dc"}
        options={["dc","ac","lowReject","highReject"]} set={coupling => edit({ coupling })} />}
    </div>
    {showEdge && <>
      <div className="scope-bank">
        <Channel settings={settings} label={paired ? c.kind === "delay" ? "Source A" : "Clock" : "Trigger source"}
          value={ch} set={source => {
            if (c.kind === "delay" && source === c.other) { edit({ source, condition: { ...c, other: ch } }); }
            else if (c.kind === "setupHold" && source === c.data) { edit({ source, condition: { ...c, data: ch } }); }
            else { edit({ source }); }
          }} />
        {bipolar ? <Choice label="Polarity" options={["positive","negative"]}
          value={trigger.slope === "falling" ? "negative" : "positive"}
          set={v => edit({ slope: v === "negative" ? "falling" : "rising" })} /> :
          <Choice label="Slope" value={trigger.slope} options={either ? ["rising","falling","either"] : ["rising","falling"]}
            set={slope => edit({ slope })} />}
      </div>
      {"low" in c ? <>
        <div className="scope-bank">
          <NumberField label={"Lower level ("+units(ch)+")"} value={c.low} set={low => put({ ...c, low })} />
          <NumberField label={"Upper level ("+units(ch)+")"} value={c.high} set={high => put({ ...c, high })} />
        </div>
        <PanelKey disabled={!range || range[0] === range[1]} onPress={() => range && put({ ...c,
          low: 0.9*range[0]+0.1*range[1], high: 0.1*range[0]+0.9*range[1] })}>Set 10% / 90%</PanelKey>
      </> : <div className="scope-bank">
        <NumberField label={"Trigger level ("+units(ch)+")"} value={trigger.levelVolts} set={levelVolts => edit({ levelVolts })} />
        <PanelKey disabled={!range} onPress={() => range && edit({ levelVolts: range[0]/2+range[1]/2 })}>Set 50%</PanelKey>
      </div>}
    </>}
    {pattern && c.bits.map((bit,i) => <div key={i} className="scope-bank">
      <Choice label={"CH"+(i+1)+" state"} value={bit}
        options={c.timing ? ["ignore","high","low"] : ["ignore","high","low","rising","falling"]}
        set={value => put({ ...c, bits: c.bits.map((b,j) => i===j ? value : b) })} />
      <NumberField label={"CH"+(i+1)+" threshold ("+units(i)+")"} value={c.levels[i]}
        set={value => put({ ...c, levels: c.levels.map((v,j) => i===j ? value : v) })} />
    </div>)}
    {(pattern || c.kind === "runt") && <label><input type="checkbox" checked={!!c.timing}
      onChange={e => put({ ...c, timing: e.target.checked ? { test: "less", upper: time } : null })} /> Qualify duration</label>}
    {paired && <div className="scope-bank">
      {c.kind === "delay" ? <Channel label="Source B" settings={settings} value={c.other} set={other => put({ ...c,other })} />
        : <Channel label="Data" settings={settings} value={c.data} set={data => put({ ...c,data })} />}
      <NumberField label={"Second level ("+units(c.kind === "delay" ? c.other : c.data)+")"} value={c.level} set={level => put({ ...c,level })} />
      {c.kind === "delay" && <Choice label="Edge B" value={c.edge} options={["rising","falling"]} set={edge => put({ ...c,edge })} />}
    </div>}
    {c.kind === "setupHold" && <>
      <Choice label="Violation" options={["setup","hold","both"]} value={c.setup == null ? "hold" : c.hold == null ? "setup" : "both"}
        set={v => put({ ...c, setup: v === "hold" ? null : c.setup ?? time, hold: v === "setup" ? null : c.hold ?? time })} />
      {c.setup != null && <NumberField label="Setup (s)" value={c.setup} min={1e-12} max={10} set={setup => put({ ...c, setup })} />}
      {c.hold != null && <NumberField label="Hold (s)" value={c.hold} min={1e-12} max={10} set={hold => put({ ...c, hold })} />}
    </>}
    {c.kind === "window" && <Choice label="Window event" value={c.event} options={["enter","exit","dwell"]} set={event => put({ ...c, event })} />}
    {(c.kind === "timeout" || c.kind === "window" && c.event === "dwell") &&
      <NumberField label={c.kind === "timeout" ? "Timeout (s)" : "Dwell (s)"} value={c.seconds} min={1e-12} max={10}
        set={seconds => put({ ...c,seconds })} />}
    {c.kind === "nth" && <div className="scope-bank">
      <NumberField label="Idle (s)" value={c.idle} min={1e-12} max={10} set={idle => put({ ...c,idle })} />
      <NumberField label="Edge count" value={c.count} min={1} integer set={count => put({ ...c,count })} />
    </div>}
    {"timing" in c && c.timing && <Limits timing={c.timing} time={time}
      outside={pattern || c.kind === "delay"} set={timing => put({ ...c,timing })} />}
    {c.kind === "video" && <div className="scope-bank">
      <Choice label="Standard" value={c.standard} options={Object.keys(rates) as (keyof typeof rates)[]}
        set={standard => put({ ...c, standard, rate: rates[standard][0], line: 1, sync: "all" })} />
      <Choice label="Rate (Hz)" value={String(c.rate)} options={rates[c.standard].map(String)} set={v => put({ ...c,rate:Number(v) })} />
      <Choice label="Sync" value={c.sync} options={["ntsc","pal"].includes(c.standard) ? ["all","line","odd","even"] : ["all","line"]}
        set={sync => put({ ...c,sync })} />
      {c.sync === "line" && <NumberField label="Line number" value={c.line} min={1} max={lines[c.standard]} integer set={line => put({ ...c,line })} />}
    </div>}
    {c.kind === "bus" && <ScopeBus settings={settings} bus={c.bus} on={c.on} scope={scope}
      set={(bus,on) => put({kind:"bus",bus,on})} />}
    <small>Use at least one sample per time limit. Trigger filters affect detection only.
      AC and low reject use 10 Hz and 75 kHz high-pass filters. High reject uses a 75 MHz low-pass.
      Noise reject weights each new sample by 25%. Signals above Nyquist may alias.</small>
  </div>;
}
