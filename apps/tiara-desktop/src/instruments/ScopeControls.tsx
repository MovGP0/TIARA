import { Dial } from "./controls/Dial";
import { PanelKey, TraceLabel } from "./controls/PanelControls";
import { colors } from "./ScopeDisplay";
import type { ScopeSettings, Vertical } from "./scopeTypes";

interface Props
{
  settings: ScopeSettings;
  selected: number;
  xy?: import("./scopeView").ScopeView["xy"];
  disabled: boolean;
  change: (settings: ScopeSettings) => void;
}

function Source({ label, value, change }: { label: string; value: number; change: (index: number) => void })
{
  return <label>{label}<select value={value} onChange={event => change(Number(event.target.value))}>
    {colors.map((color, i) => <option key={color} value={i}>CH{i + 1}</option>)}
  </select></label>;
}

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
  return <fieldset disabled={disabled}>
    <div className="scope-row">
      <TraceLabel channel={colors[selected]}>CH{selected + 1} · Vertical</TraceLabel>
      <PanelKey pressed={enabled} channel={colors[selected]} onPress={() => vertical({ enabled: !enabled })}>
        {enabled ? "Enabled" : "Off"}
      </PanelKey>
      <PanelKey pressed={cursors.enabled} onPress={() => cursor({ enabled: !cursors.enabled })}>Cursors</PanelKey>
    </div>
    {cursors.enabled ? <>
      {xy?.enabled ? <small>X CH{xy.x+1} · Y CH{xy.y+1}</small> :
        <Source label="Cursor source" value={cursors.source} change={source => cursor({ source })} />}
      {["A", "B"].map((letter, i) =>
      {
        const { voltsPerDiv: scale, offsetVolts: offset } = selectedCursor;
        const set = (key: "timeDiv" | "voltageDiv", div: number, limit: number) =>
          cursor({ [key]: cursors[key].map((prior, j) => i === j ? Math.max(-limit, Math.min(limit, div)) : prior) });
        return <div key={letter} className="scope-bank">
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
        </div>;
      })}
    </> : <>
      <div className="scope-bank" key={selected}>
        <Dial label={voltage.unit === "V" ? "Volts/div" : voltage.unit + "/div"} unit={voltage.unit} disabled={disabled} min={1e-30} max={1e30}
          value={voltsPerDiv} logarithmic coarse={2} fine={1.05}
          onChange={voltsPerDiv => vertical({ voltsPerDiv })} />
        <Dial label="Vertical offset" {...voltage} disabled={disabled} value={offsetVolts}
          coarse={voltsPerDiv / 2} fine={voltsPerDiv / 20} onChange={offsetVolts => vertical({ offsetVolts })} />
      </div>
      <div className="scope-bank">
        <Dial label="Time/div" unit="s" disabled={disabled} min={1e-10} max={100} value={secondsPerDiv}
          logarithmic coarse={2} fine={1.05} onChange={secondsPerDiv => change({ ...settings, secondsPerDiv })} />
        <Dial label="Horizontal position" unit="s" disabled={disabled} min={-5 * secondsPerDiv} max={5 * secondsPerDiv}
          value={positionDiv * secondsPerDiv} coarse={secondsPerDiv / 2} fine={secondsPerDiv / 20}
          onChange={value => change({ ...settings, positionDiv: Math.min(5, Math.max(-5, value / secondsPerDiv)) })} />
      </div>
      {settings.acquisition?.mode !== "roll" && (!trigger.condition || trigger.condition.kind === "edge") && <>
      <div className="scope-edge">
        <Source label="Trigger source" value={trigger.source} change={source => edge({ source })} />
        <label>Slope<select value={trigger.slope}
          onChange={event => edge({ slope: event.target.value as typeof trigger.slope })}>
          <option value="rising">Rising</option><option value="falling">Falling</option><option value="either">Either</option>
        </select></label>
        <label>Trigger<select value={trigger.auto ? "auto" : "normal"} onChange={event => edge({ auto: event.target.value === "auto" })}>
          <option value="auto">Auto</option><option value="normal">Normal</option>
        </select></label>
      </div>
      <Dial label="Trigger level" {...voltage} unit={source.unit ?? "V"} disabled={disabled} value={trigger.levelVolts}
        coarse={source.voltsPerDiv / 2} fine={source.voltsPerDiv / 20} onChange={levelVolts => edge({ levelVolts })} />
      </>}
    </>}
  </fieldset>;
}
