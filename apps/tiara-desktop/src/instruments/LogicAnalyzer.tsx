import { useState } from "react";
import type { Snapshot } from "../types";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { Dial } from "./controls/Dial";
import { readingText } from "./controls/units";
import type { LogicCapture, LogicChannel, LogicSettings, Transition } from "./digitalTypes";
import { LogicWord, logicMode, useLogicProbes } from "./logicControls";
import { useBench, type Preferences } from "./useBench";

const levelName = { high: "1", low: "0", dontCare: "X", highImpedance: "Z" };
const y = { high: 4, low: 22, dontCare: 13, highImpedance: 13 };

function TimingRow({ transitions, capture }: { transitions: Transition[]; capture: LogicCapture })
{
  const path = { signal: "", dontCare: "", highImpedance: "" };
  const x = (ps: number) => Math.round((ps - capture.startPs) * 1000 / (capture.endPs - capture.startPs));
  let last = -1;
  for (let i = 0; i < transitions.length; i++)
  {
    const { level, atPs } = transitions[i];
    const a = x(atPs);
    const b = x(transitions[i + 1]?.atPs ?? capture.endPs);
    if (level === "dontCare" || level === "highImpedance")
    {
      path[level] += "M" + a + " 13H" + Math.max(a + 1, b);
    }
    else if (a !== last || b > a)
    {
      const prior = transitions[i - 1]?.level;
      path.signal += "M" + a + " " + y[prior ?? level] + "V" + y[level] + "H" + b;
      last = a;
    }
  }
  return <svg viewBox="0 0 1000 26" preserveAspectRatio="none" aria-hidden="true">
    <path d={path.signal} stroke="currentColor" />
    <path d={path.dontCare} stroke="#fb958c" strokeWidth={8} />
    <path d={path.highImpedance} stroke="#edb7ff" strokeDasharray="5 3" />
  </svg>;
}

function Timing({ capture, settings, selected, select }: {
  capture?: LogicCapture | null; settings: LogicSettings; selected: number; select: (i: number) => void;
})
{
  const { cursors } = settings;
  const time = (div: number) => capture && capture.startPs + (div + 5) * (capture.endPs - capture.startPs) / 10;
  const cursorTimes = cursors.enabled ? cursors.timeDiv.map(time) : [capture?.endPs];
  const values = <T extends { atPs: number }>(items: T[], describe: (item: T) => string) =>
    cursorTimes.map(ps =>
    {
      if (ps == null) { return "—"; }
      for (let i = items.length - 1; i >= 0; i--)
      {
        if (items[i].atPs <= ps) { return describe(items[i]); }
      }
      return "—";
    }).join(" / ");
  return <div className="timing">
    <div className="timing-traces">
      {settings.channels.map((channel, i) =>
      {
        const transitions = capture?.channels[i] ?? [];
        return <button key={i} type="button" aria-pressed={i === selected} data-enabled={channel.enabled}
          onClick={() => select(i)}>
          <b title={channel.label}>{channel.label || "D" + i}</b>
          <span>{channel.enabled ? values(transitions, item => levelName[item.level]) : "Off"}</span>
          {channel.enabled && capture && !!transitions.length && <TimingRow transitions={transitions} capture={capture} />}
        </button>;
      })}
      <div className="timing-grid">
        {capture && capture.triggerPs !== null && <i className="logic-trigger"
          style={{ left: (capture.triggerPs - capture.startPs) * 100 / (capture.endPs - capture.startPs) + "%" }}>T</i>}
        {cursors.enabled && cursors.timeDiv.map((div, i) =>
          <i className="logic-marker" key={i} style={{ left: (div + 5) * 10 + "%" }}>{i === 0 ? "A" : "B"}</i>)}
      </div>
    </div>
    {capture?.buses.map(({ group, words }) =>
      <div key={group} className="logic-bus">Bus {group} · {values(words, word => word.bits)}</div>)}
    <small>Values at {cursors.enabled ? "A / B" : "end"} · <b>X unknown</b> · <em>Z high impedance</em></small>
  </div>;
}

export function LogicAnalyzer({ sheet, prefs }: { sheet: Snapshot; prefs: Preferences<"analyzer"> })
{
  const { channels, input } = useLogicProbes(sheet);
  const { panel, settings, change, send, error, retry, view } = useBench("analyzer", sheet, prefs, logicMode, channels);
  const [selected, select] = useState(0);
  const { trigger, cursors, secondsPerDiv, positionDiv } = settings;
  const channel = settings.channels[selected];
  const running = !!panel && panel.mode !== "stop";
  const connected = channels.some(c => settings.channels[c.number - 1].enabled);
  function edit(patch: Partial<LogicChannel>)
  {
    void change({ channels: settings.channels.map((item, i) => i === selected ? { ...item, ...patch } : item) });
  }
  const edge = (patch: Partial<LogicSettings["trigger"]>) => change({ trigger: { ...trigger, ...patch } });
  function chooseTrigger(kind: LogicSettings["trigger"]["kind"])
  {
    // Auto starts with wildcards. The pattern detector needs one constrained lane.
    if (kind === "pattern" && /^-+$/.test(trigger.pattern))
    {
      const source = channels.find(c => settings.channels[c.number - 1].enabled);
      const bit = source ? source.number - 1 : selected;
      void edge({ kind, pattern: "-".repeat(bit) + "1" + "-".repeat(15 - bit) });
      return;
    }
    void edge({ kind });
  }
  const clamp = (div: number) => Math.min(5, Math.max(-5, div));
  return <>
    <div className="logic-actions vi-summary">
      <Indicator state={!connected ? "disconnected" : running ? "live" : "stopped"}
        detail={panel?.mode === "single" ? "Armed" : readingText(secondsPerDiv, "s") + "/div"} />
      <PanelKey disabled={!panel || !connected && !running} onPress={() => send(running ? "stop" : "run")}>
        {running ? "Stop" : "Run"}
      </PanelKey>
      <PanelKey disabled={!panel || !connected} onPress={() => send("single")}>Single</PanelKey>
      <PanelKey disabled={!panel} onPress={() => send("reset")}>Clear</PanelKey>
      <PanelKey pressed={cursors.enabled} disabled={!panel}
        onPress={() => change({ cursors: { ...cursors, enabled: !cursors.enabled } })}>Cursors</PanelKey>
    </div>
    {error && <span role="alert">{error}</span>}
    {view.state === "error" && <PanelKey onPress={retry}>Retry</PanelKey>}
    <div className="logic-body">
      <Timing capture={panel?.capture} settings={settings} selected={selected} select={select} />
      <div className="logic-bank">
        {input(selected)}
        <fieldset disabled={!panel} className="logic-bank">
          <div className="logic-pair">
            <label>Label<input key={selected} maxLength={32} defaultValue={channel.label}
              onBlur={event => { if (channel.label !== event.target.value) { edit({ label: event.target.value }); } }}
              onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }} /></label>
            <label>Group<select value={channel.group} onChange={event => edit({ group: Number(event.target.value) })}>
              {[0, 1, 2, 3, 4].map(group => <option key={group} value={group}>{group ? "Bus " + group : "None"}</option>)}
            </select></label>
          </div>
          <PanelKey pressed={channel.enabled} onPress={() => edit({ enabled: !channel.enabled })}>D{selected} enabled</PanelKey>
          <Dial key={selected} label="Threshold" unit="V" min={-10} max={10} value={channel.thresholdVolts}
            disabled={!panel} coarse={0.1} fine={0.01} onChange={thresholdVolts => edit({ thresholdVolts })} />
          <small>Digital inputs already supply logic levels.</small>
          <div className="logic-pair">
            <label>Trigger<select value={trigger.kind}
              onChange={event => chooseTrigger(event.target.value as LogicSettings["trigger"]["kind"])}>
              <option value="auto">Auto</option><option value="rising">Rising</option>
              <option value="falling">Falling</option><option value="pattern">Pattern</option>
            </select></label>
            <label>Source<select value={trigger.source} disabled={trigger.kind === "auto" || trigger.kind === "pattern"}
              onChange={event => edge({ source: Number(event.target.value) })}>
              {settings.channels.map((_, i) => <option key={i} value={i}>D{i}</option>)}
            </select></label>
          </div>
          {trigger.kind === "pattern" && <LogicWord wildcard label="D0 to D15 · - matches any" length={16}
            bits={trigger.pattern} change={pattern => edge({ pattern })} />}
          <Dial label="Time/div" unit="s" min={1e-10} max={100} value={secondsPerDiv} disabled={!panel}
            logarithmic coarse={2} fine={1.05} onChange={secondsPerDiv => change({ secondsPerDiv })} />
          <Dial label="Trigger position" unit="s" min={-5 * secondsPerDiv} max={5 * secondsPerDiv}
            value={positionDiv * secondsPerDiv} disabled={!panel} coarse={secondsPerDiv / 2} fine={secondsPerDiv / 20}
            onChange={time => change({ positionDiv: clamp(time / secondsPerDiv) })} />
        </fieldset>
      </div>
    </div>
    {cursors.enabled && <div className="logic-fields">
      {["A", "B"].map((letter, i) => <Dial key={i} label={"Cursor " + letter} unit="s" disabled={!panel}
        min={(-5 - positionDiv) * secondsPerDiv} max={(5 - positionDiv) * secondsPerDiv}
        value={(cursors.timeDiv[i] - positionDiv) * secondsPerDiv} coarse={secondsPerDiv / 5} fine={secondsPerDiv / 50}
        onChange={t => change({ cursors: { ...cursors, timeDiv: cursors.timeDiv.map((prior, j) =>
          i === j ? clamp(t / secondsPerDiv + positionDiv) : prior) } })} />)}
      <b>Δt {readingText((cursors.timeDiv[1] - cursors.timeDiv[0]) * secondsPerDiv, "s")}</b>
    </div>}
  </>;
}
