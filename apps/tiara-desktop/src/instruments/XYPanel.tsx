import { useEffect, useMemo, useState } from "react";
import { Dial } from "./controls/Dial";
import { Rsx } from "./Rsx";
import { benchPanel, useVoltagePorts, type PanelProps } from "./BenchPanel";
import { useBench } from "./useBench";
import { downloadCsv } from "./csv";
import "./xy-plot.css";
import { guideModel, legend, type FrequencyRatio } from "./XYGuide";
import { cursorAxis, type Crossing, type CursorAxis } from "./xyCursors";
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
  const [ratio, setRatio] = useState<FrequencyRatio>("1:1");
  const examples = useMemo(() => guide ? legend(ratio) : [], [guide, ratio]);
  type RecorderCommand = "Record" | "Fit" | "Follow" | "Cursors" | "Guide" | "Clear" | "Export" | "Retry"
    | { Axis: XYSettings["axis"] } | { Mode: XYSettings["mode"] } | { Window: number } | { Link: CursorAxis }
    | { Polar: Crossing } | { Ratio: FrequencyRatio };
  function control(action: RecorderCommand) {
    switch (action) {
      case "Record": return send({ pause: recording });
      case "Fit": return fit();
      case "Follow": if (follow) { void change({ xOffset }); } return setFollow(!follow);
      case "Cursors": return change({ cursors: { ...cursors, enabled: !cursors.enabled } });
      case "Guide": setRatio("1:1"); return setGuide(!guide);
      case "Clear": return send("clear");
      case "Export": return save();
      case "Retry": return retry();
    }
    if ("Ratio" in action) { return setRatio(action.Ratio); }
    if ("Mode" in action) { return change({ mode: action.Mode }); }
    if ("Window" in action) { return change({ window: action.Window }); }
    if ("Link" in action) { return setLinked({ ...linked, [action.Link]: !linked[action.Link] }); }
    if ("Polar" in action) {
      const name = action.Polar;
      return setPolar(polar.includes(name) ? polar.filter(p => p !== name) : [...polar, name]);
    }
    const timed = action.Axis === "time";
    const scale = timed ? 64 / settings.sampleRateHz : 1;
    return change({ axis: action.Axis, xOffset: timed ? -4 * scale : 0, xPerDiv: scale });
  }
  return <Rsx view="XyRecorder" send={control} snapshot={{
    ready, recording, active: !!panel, count: points.length, follow, time, axis, mode, window: count,
    guide: guide && axis === "signal" ? guideModel(displayed, ratio, examples) : null,
    linked: [linked.xDiv, linked.yDiv], polar, error: error || null, retry: view.state === "error",
    graph: { points, xPerDiv, yPerDiv, xOffset, yOffset, cursors },
  }} slots={{
    scales: <>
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
    </>,
    cursors: <>{cursor("xDiv", 0)}{cursor("yDiv", 0)}{cursor("xDiv", 1)}{cursor("yDiv", 1)}</>,
    leads: <>{!time && port(0, "X input")}{port(1, "Y input")}</>,
  }} />;
}

export const XYPanel = benchPanel("xy", "XY recorder", "2 axes", Recorder);
