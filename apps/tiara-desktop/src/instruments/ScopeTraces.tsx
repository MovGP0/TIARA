import { useEffect, useMemo } from "react";
import { pixels, remember, trails, type Screen } from "./scopeProjection";
import { sampleX } from "./scopeView";
import { useScopeSession } from "./scopeSession";
import type { ScopeSettings, Capture, Vertical } from "./scopeTypes";

export const colors = ["ch1", "ch2", "ch3", "ch4"] as const;
export const row = (value: number, channel: Vertical) => 400 - (value + channel.offsetVolts) * 100 / channel.voltsPerDiv;

interface Props
{
  capture: Capture;
  settings: ScopeSettings;
  screen: Screen;
  stored?: boolean;
  live?: boolean;
}

export function Traces({ capture, settings, stored, screen, live }: Props)
{
  const { history } = useScopeSession();
  const stamp = capture.startSeconds;
  const duration = live && !capture.timesSeconds ? screen.persistence : 0;
  const key = JSON.stringify([settings.channels, settings.positionDiv, settings.secondsPerDiv, duration]);
  const points = useMemo(() => {
    const x = sampleX(capture, settings);
    return capture.channels.map((trace, index) =>
    {
      const channel = settings.channels[index];
      if (!trace || !channel.enabled) { return ""; }
      return pixels(trace.volts, x).map(i =>
        x(i).toFixed(2) + "," + row(trace.volts[i], channel).toFixed(2)).join(" ");
    });
  }, [capture, settings]);

  useEffect(() => {
    if (!live) { return; }
    const x = sampleX(capture, settings);
    const cells = duration ? capture.channels.map((trace, j) => {
      const indices: number[] = [];
      if (trace && settings.channels[j].enabled)
      {
        trace.volts.forEach((v, i) => {
          const a = Math.floor(x(i) / 2), b = Math.floor(row(v, settings.channels[j]) / 2);
          if (a >= 0 && a < 500 && b >= 0 && b < 400) { indices.push(b * 500 + a); }
        });
      }
      return indices;
    }) : [];
    remember(history, key, stamp, cells, duration);
  }, [live, history, key, stamp, capture, settings, duration]);

  const x = sampleX(capture, settings);
  return <g className={stored ? "scope-reference" : "scope-samples"} opacity={screen.intensity}>
    {!!duration && key === history.key && Array.from(trails(history, stamp, duration), ([layer, d]) =>
    {
      const grade = Math.floor(layer / 4) % 5;
      const color = ["#4679ed", "#21c9f3", "#5aef8e", "#ffda50", "#ff735e"][grade];
      return <path key={layer} d={d} className="vi-trace" data-channel={colors[Math.floor(layer / 20)]}
        style={{ stroke: screen.grade ? color : "var(--vi-color)", strokeWidth: 2 }}
        opacity={(layer % 4 + 1) * (grade + 2) / 24} />;
    })}
    {points.map((line, i) =>
    {
      if (!line) { return null; }
      const peaks = capture.channels[i]?.peaks;
      if (peaks)
      {
        const channel = settings.channels[i];
        const intervals = Math.max(0, (capture.channels[i]?.volts.length ?? 1) - 1);
        const stride = intervals / Math.max(1, peaks.length - 1);
        const d = peaks.map((pair,j) => pair ?
          "M" + x(j * stride).toFixed(2) + "," + row(pair[0], channel).toFixed(2) + "V" + row(pair[1], channel).toFixed(2) : "").join("");
        return <path className="vi-trace" key={i} data-channel={colors[i]} d={d} strokeLinecap="round" fill="none" />;
      }
      return screen.dots ?
        <path key={i} className="vi-trace" data-channel={colors[i]} strokeLinecap="round"
          d={"M" + line.split(" ").join("h0.01M") + "h0.01"} fill="none" /> :
        <polyline key={i} className="vi-trace" data-channel={colors[i]} points={line} />;
    })}
  </g>;
}
