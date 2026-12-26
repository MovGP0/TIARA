import { useEffect, useState } from "react";
import { Dial } from "./controls/Dial";
import { Indicator, PanelKey } from "./controls/PanelControls";
import { benchPanel, useVoltagePorts, type PanelProps } from "./BenchPanel";
import { useBench } from "./useBench";
import { downloadCsv } from "./csv";
import { XYPlot } from "./XYPlot";
import { XYGuide } from "./XYGuide";
import { crossings, cursorAxis, type Crossing, type CursorAxis } from "./xyCursors";
import type { XYSettings } from "./xyTypes";
import "./receiver.css";

function Recorder({ sheet, prefs }: PanelProps<"xy">)
{
  const { port, channels } = useVoltagePorts(sheet, 2);
  const [time, setTime] = useState(prefs.settings.axis === "time");
  const [follow, setFollow] = useState(true);
  const [linked, setLinked] = useState({ xDiv: false, yDiv: false });
  const [polar, setPolar] = useState<Crossing[]>([]);
  const [guide, setGuide] = useState(false);
  const bound = channels.filter(channel => !time || channel.number === 2);
  const { panel, settings, change, send, error, retry, view } = useBench("xy", sheet, prefs, { type: "waveform" }, bound);
  const { axis, mode, window: count, xPerDiv, yPerDiv, yOffset, cursors } = settings;
  // Changing the active leads replaces the stream binding. Wait for the
  // native axis reply so the in-flight settings command keeps its owner.
  const appliedAxis = panel?.settings.axis;
  useEffect(() =>
  {
    if (appliedAxis && (appliedAxis === "time") !== time)
    {
      setTime(appliedAxis === "time");
      setFollow(appliedAxis === "time");
    }
  }, [appliedAxis, time]);
  const points = panel?.points ?? [];
  const last = points.at(-1);
  const xOffset = time && follow && last ? Math.min(settings.xOffset, 4.8 * xPerDiv - last.x) : settings.xOffset;
  const displayed = { ...settings, xOffset };
  const ready = !!panel && bound.length === (time ? 1 : 2);
  const recording = !!panel && !panel.paused;
  const xUnit = time ? "s" : "V";
  function save()
  {
    downloadCsv("xy.csv", time ? "time_ps,x_seconds,y_volts" : "time_ps,x_volts,y_volts",
      points.map(({ atPs, x, y }) => [atPs, x, y]));
  }
  function fit()
  {
    function limits(values: number[], divisions: number, fallback: number)
    {
      const min = Math.min(...values);
      const max = Math.max(...values);
      const span = max / divisions - min / divisions;
      return { offset: -(min / 2 + max / 2), scale: Number(span.toPrecision(3)) || fallback };
    }
    const x = limits(points.map(p => p.x), 9, xPerDiv);
    const y = limits(points.map(p => p.y), 7, yPerDiv);
    setFollow(false);
    void change({ xOffset: x.offset, xPerDiv: x.scale, yOffset: y.offset, yPerDiv: y.scale });
  }
  function cursor(key: CursorAxis, i: number)
  {
    const horizontal = key === "xDiv";
    const { values, scale, min, max, move } = cursorAxis(displayed, key);
    return <Dial label={(horizontal ? "X " : "Y ") + (i ? "B" : "A")} unit={horizontal ? xUnit : "V"}
      disabled={!panel} value={values[i]} coarse={scale / 4} fine={scale / 40} min={min} max={max}
      onChange={v => change({ cursors: { ...cursors, [key]: move(i, v, axis === "signal" && linked[key]) } })} />;
  }
  return <>
    <div className="bench-keys vi-summary">
      <Indicator state={!ready ? "disconnected" : recording ? "live" : "stopped"} detail={points.length + " points"} />
      <PanelKey disabled={!ready && !recording} onPress={() => send({ pause: recording })}>
        {recording ? "Pause" : "Record"}
      </PanelKey>
      <PanelKey disabled={!points.length} onPress={fit}>Fit</PanelKey>
      {time && <PanelKey disabled={!panel} pressed={follow} onPress={() =>
      {
        if (follow) { void change({ xOffset }); }
        setFollow(!follow);
      }}>Follow</PanelKey>}
      <PanelKey disabled={!panel} pressed={cursors.enabled}
        onPress={() => change({ cursors: { ...cursors, enabled: !cursors.enabled } })}>Cursors</PanelKey>
      {axis === "signal" && <PanelKey pressed={guide} onPress={() => setGuide(!guide)}>Lissajous</PanelKey>}
      <PanelKey disabled={!panel} onPress={() => send("clear")}>Clear</PanelKey>
      <PanelKey disabled={!points.length} onPress={save}>Export CSV</PanelKey>
    </div>
    {error && <span role="alert">{error}</span>}
    {view.state === "error" && <PanelKey onPress={retry}>Retry</PanelKey>}
    <div className="receiver">
      <XYPlot points={points} settings={displayed} polar={polar} />
      <fieldset className="receiver-bank" disabled={!panel}>
        <div className="bench-pair">
          <label>Horizontal<select value={axis} onChange={event =>
          {
            const timed = event.target.value === "time";
            const scale = timed ? 64 / settings.sampleRateHz : 1;
            void change({ axis: timed ? "time" : "signal", xOffset: timed ? -4 * scale : 0, xPerDiv: scale });
          }}>
            <option value="signal">X signal</option><option value="time">Time</option>
          </select></label>
          <label>Mode<select value={mode} onChange={event => change({ mode: event.target.value as XYSettings["mode"] })}>
            <option value="momentary">Momentary</option><option value="average">Average</option><option value="rms">RMS</option>
          </select></label>
        </div>
        {mode !== "momentary" && <label>Window (samples)<input type="number" key={count} min={1} max={1024}
          defaultValue={count} onKeyDown={event => { if (event.key === "Enter") { event.currentTarget.blur(); } }}
          onBlur={event =>
          {
            const n = event.target.valueAsNumber;
            if (event.target.validity.valid && Number.isInteger(n)) { void change({ window: n }); }
            else { event.target.value = String(count); }
          }} /></label>}
        <Dial label="Sample rate" unit="Hz" min={1} max={5e8} coarse={2} fine={1.01}
          logarithmic value={settings.sampleRateHz} onChange={sampleRateHz => change({ sampleRateHz })} />
        <Dial label="X scale/div" unit={xUnit} min={1e-18} max={1e12} coarse={2} fine={1.01}
          logarithmic value={xPerDiv} onChange={xPerDiv => change({ xPerDiv })} />
        <Dial label="X offset" unit={xUnit} min={-1e12} max={1e12} coarse={xPerDiv} fine={xPerDiv / 20}
          value={xOffset} onChange={xOffset => { setFollow(false); void change({ xOffset }); }} />
        <Dial label="Y scale/div" unit="V" min={1e-18} max={1e12} coarse={2} fine={1.01}
          logarithmic value={yPerDiv} onChange={yPerDiv => change({ yPerDiv })} />
        <Dial label="Y offset" unit="V" min={-1e12} max={1e12} coarse={yPerDiv} fine={yPerDiv / 20}
          value={yOffset} onChange={yOffset => change({ yOffset })} />
      </fieldset>
    </div>
    {cursors.enabled && <>
      {axis === "signal" && <div className="bench-keys">
        <div className="bench-keys" role="group" aria-label="Link cursors">
          Link
          {(["xDiv", "yDiv"] as const).map(key =>
            <PanelKey key={key} disabled={!panel} pressed={linked[key]}
              onPress={() => setLinked({ ...linked, [key]: !linked[key] })}>
              {key === "xDiv" ? "ABX" : "ABY"}
            </PanelKey>)}
        </div>
        <div className="bench-keys" role="group" aria-label="Polar crossings">
          Polar
          {crossings.map(name => <PanelKey key={name} disabled={!panel} pressed={polar.includes(name)}
            onPress={() => setPolar(polar.includes(name) ? polar.filter(p => p !== name) : [...polar, name])}>
            {name}
          </PanelKey>)}
        </div>
      </div>}
      <div className="bench-fields">
        {cursor("xDiv", 0)}{cursor("yDiv", 0)}{cursor("xDiv", 1)}{cursor("yDiv", 1)}
      </div>
    </>}
    {guide && axis === "signal" && <XYGuide settings={displayed} />}
    <div className="bench-fields">{!time && port(0, "X input")}{port(1, "Y input")}</div>
  </>;
}

export const XYPanel = benchPanel("xy", "XY recorder", "2 axes", Recorder);
