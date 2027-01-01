import { Fragment } from "react";
import { Dial } from "../controls/Dial";
import { Rsx } from "../Rsx";
import type { Slope } from "../scopeTrigger";
import type { ScopeSettings, Vertical } from "../scopeTypes";

interface Props
{
  settings: ScopeSettings;
  selected: number;
  xy?: import("../scopeView").ScopeView["xy"];
  disabled: boolean;
  change: (settings: ScopeSettings) => void;
}

type Command =
  | { type: "ToggleChannelCommand" | "ToggleCursorsCommand" }
  | { type: "TriggerSourceCommand" | "CursorSourceCommand"; source: number }
  | { type: "SlopeCommand"; slope: Slope }
  | { type: "SweepCommand"; auto: boolean };

export function ScopeControls({ settings, selected, disabled, change, xy }: Props)
{
  const { channels, trigger, secondsPerDiv, positionDiv, cursors } = settings;
  const { enabled, voltsPerDiv, offsetVolts } = channels[selected];
  const vertical = (item: Partial<Vertical>) =>
    change({ ...settings, channels: channels.map((prior, i) => i === selected ? { ...prior, ...item } : prior) });
  const edge = (item: Partial<typeof trigger>) => change({ ...settings, trigger: { ...trigger, ...item } });
  const cursor = (item: Partial<typeof cursors>) => change({ ...settings, cursors: { ...cursors, ...item } });
  const source = channels[trigger.source];
  const xCursor = xy?.enabled ? channels[xy.x] : undefined;
  const selectedCursor = channels[xy?.enabled ? xy.y : cursors.source];
  const voltage = { min: -1e30, max: 1e30, unit: channels[selected].unit ?? "V" };
  function dispatch(command: Command) {
    switch (command.type) {
      case "ToggleChannelCommand": return vertical({ enabled: !enabled });
      case "ToggleCursorsCommand": return cursor({ enabled: !cursors.enabled });
      case "CursorSourceCommand": return cursor({ source: command.source });
      case "TriggerSourceCommand": return edge({ source: command.source });
      case "SlopeCommand": return edge({ slope: command.slope });
      case "SweepCommand": return edge({ auto: command.auto });
    }
  }
  function cursorPair(letter: string, i: number) {
        const { voltsPerDiv: scale, offsetVolts: offset } = selectedCursor;
        const set = (key: "timeDiv" | "voltageDiv", div: number, limit: number) =>
          cursor({ [key]: cursors[key].map((prior, j) => i === j ? Math.max(-limit, Math.min(limit, div)) : prior) });
        return <>
          {xCursor ? <Dial label={"X " + letter} unit={xCursor.unit ?? "V"} disabled={disabled}
            min={-5 * xCursor.voltsPerDiv - xCursor.offsetVolts} max={5 * xCursor.voltsPerDiv - xCursor.offsetVolts}
            value={cursors.timeDiv[i] * xCursor.voltsPerDiv - xCursor.offsetVolts}
            coarse={xCursor.voltsPerDiv / 5} fine={xCursor.voltsPerDiv / 50}
            onChange={value => set("timeDiv", (value + xCursor.offsetVolts) / xCursor.voltsPerDiv, 5)} /> :
          <Dial label={"Time " + letter} unit="s" disabled={disabled}
            min={(-5 - positionDiv) * secondsPerDiv} max={(5 - positionDiv) * secondsPerDiv}
            value={(cursors.timeDiv[i] - positionDiv) * secondsPerDiv}
            coarse={secondsPerDiv / 5} fine={secondsPerDiv / 50}
            onChange={value => set("timeDiv", value / secondsPerDiv + positionDiv, 5)} />}
          <Dial label={(xCursor ? "Y " : selectedCursor.unit && selectedCursor.unit !== "V" ? "Level " : "Voltage ") + letter} unit={selectedCursor.unit ?? "V"} disabled={disabled}
            min={-4 * scale - offset} max={4 * scale - offset} value={cursors.voltageDiv[i] * scale - offset}
            coarse={scale / 5} fine={scale / 50}
            onChange={value => set("voltageDiv", (value + offset) / scale, 4)} />
        </>;
  }
  return <Rsx view="ScopeControls" snapshot={{
    enabled, selected, disabled, cursors: cursors.enabled ? cursors.source : undefined,
    xy: xy?.enabled ? [xy.x, xy.y] : undefined,
    edge: settings.acquisition?.mode !== "roll" && (!trigger.condition || trigger.condition.kind === "edge") ? trigger : undefined,
  }} send={dispatch} slots={{
    cursorA: cursorPair("A", 0), cursorB: cursorPair("B", 1),
    vertical: <Fragment key={selected}>
        <Dial label={voltage.unit === "V" ? "Volts/div" : voltage.unit + "/div"} unit={voltage.unit} disabled={disabled} min={1e-30} max={1e30}
          value={voltsPerDiv} logarithmic coarse={2} fine={1.05}
          onChange={voltsPerDiv => vertical({ voltsPerDiv })} />
        <Dial label="Vertical offset" {...voltage} disabled={disabled} value={offsetVolts}
          coarse={voltsPerDiv / 2} fine={voltsPerDiv / 20} onChange={offsetVolts => vertical({ offsetVolts })} />
    </Fragment>,
    horizontal: <>
        <Dial label="Time/div" unit="s" disabled={disabled} min={1e-10} max={100} value={secondsPerDiv}
          logarithmic coarse={2} fine={1.05} onChange={secondsPerDiv => change({ ...settings, secondsPerDiv })} />
        <Dial label="Horizontal position" unit="s" disabled={disabled} min={-5 * secondsPerDiv} max={5 * secondsPerDiv}
          value={positionDiv * secondsPerDiv} coarse={secondsPerDiv / 2} fine={secondsPerDiv / 20}
          onChange={value => change({ ...settings, positionDiv: Math.min(5, Math.max(-5, value / secondsPerDiv)) })} />
    </>,
    level: <Dial label="Trigger level" {...voltage} unit={source.unit ?? "V"} disabled={disabled} value={trigger.levelVolts}
        coarse={source.voltsPerDiv / 2} fine={source.voltsPerDiv / 20} onChange={levelVolts => edge({ levelVolts })} />
  }} />;
}
