import { useEffect, useId, useState } from "react";
import { Rsx } from "./Rsx";
import { benchPanel, useVoltagePorts, type PanelProps } from "./BenchPanel";
import { useBench } from "./useBench";
import { downloadCsv } from "./csv";
import type { XYSettings } from "./xyTypes";
import "./controls/controls.css";
import "./xy-plot.css";
import "./receiver.css";

type RecorderCommand = "Clear" | "Retry" | "Export" | { Pause: boolean } | { Change: XYSettings };

function Recorder({ sheet, prefs }: PanelProps<"xy">) {
  const id = useId();
  const { port, channels } = useVoltagePorts(sheet, 2);
  const [time, setTime] = useState(prefs.settings.axis === "time");
  const bound = channels.filter(channel => !time || channel.number === 2);
  const { panel, settings, change, send, error, retry, view } = useBench("xy", sheet, prefs, { type: "waveform" }, bound);
  // Keep the existing stream until the native device acknowledges the axis change.
  const appliedAxis = panel?.settings.axis;
  useEffect(() => {
    if (appliedAxis) setTime(appliedAxis === "time");
  }, [appliedAxis]);
  const points = panel?.points ?? [];
  function dispatch(command: RecorderCommand) {
    switch (command) {
      case "Retry": return retry();
      case "Clear": return send("clear");
      case "Export": return downloadCsv("xy.csv", time ? "time_ps,x_seconds,y_volts" : "time_ps,x_volts,y_volts",
        points.map(({ atPs, x, y }) => [atPs, x, y]));
    }
    return "Pause" in command ? send({ pause: command.Pause }) : change(command.Change);
  }
  return <Rsx view="XyRecorder" send={dispatch} snapshot={{
    id, settings, time, points, leads: bound.length, paused: panel?.paused, error, retry: view.state === "error",
  }} slots={{ leads: <>{!time && port(0, "X input")}{port(1, "Y input")}</> }} />;
}

export const XYPanel = benchPanel("xy", "XY recorder", "2 axes", Recorder);
