import { Rsx } from "../Rsx";
import { useMemo, useState } from "react";
import { axes, type Capture } from "../characteristics";
import { quantity, readingText } from "../controls/units";
import { downloadCsv } from "../csv";

const colors = ["#6bc6ff", "#64e0b0", "#ffba62", "#f789a9", "#bd9bff", "#faea80", "#a9deff", "#fc8a5d"];
const strokes = ["", "8 4", "2 3", "12 3 2 3", "5 3", "14 5", "6 3 1 3", "10 5 2 5"];
const left = 85, right = 588, top = 14, bottom = 232;

function exportSweep({ request: r, curves }: Capture)
{
  const { x, y } = axes[r.mode];
  const bias = r.mode === "output" ? "IB_A" : "VCE_V";
  downloadCsv(`${r.device}-${r.mode}.csv`,
    "device,mode,temperature_C," + (r.device === "diode" ? "" : bias + ",") +
    `${x}_V,${y}_A,IS_A,N,BF,XTB,VAF_V`, curves.flatMap(curve => curve.samples.map(([v, i]) =>
      [r.device, r.mode, curve.temperatureC, ...(curve.bias === null ? [] : [curve.bias]), v, i,
        r.saturationA, r.emission, ...(r.device === "diode" ? ["", "", ""] : [r.beta, r.betaExponent, r.earlyV])])));
}

export function CharacteristicPlot({ capture }: { capture: Capture })
{
  const { request, curves } = capture;
  const { temperaturesC, biases, mode, startV, stopV, points } = request;
  const [cursor, inspect] = useState(Math.round((points - 1) * (mode === "output" ? 0.6 : 0.9)));
  const [bias, select] = useState(0);
  const [log, scale] = useState(false);
  const { x: vx, y: current } = axes[mode];
  const [low, high] = [Math.min(startV, stopV), Math.max(startV, stopV)];
  const selected = curves.filter(c => c.bias === null || c.bias === biases[bias]);
  const x = (v: number) => left + (v - low) / (high - low) * (right - left);
  const voltage = selected[0].samples[cursor][0];
  const reference = selected[0].samples[cursor][1];
  const chart = useMemo(() =>
  {
    const value = (i: number) => log ? Math.log10(Math.abs(i)) : i;
    let min = log ? Infinity : 0, max = log ? -Infinity : 0;
    for (const curve of curves)
    {
      for (const [, i] of curve.samples)
      {
        const a = value(i);
        if (!Number.isFinite(a)) { continue; }
        min = Math.min(min, a);
        max = Math.max(max, a);
      }
    }
    if (!Number.isFinite(min)) { return null; }
    if (log) { min = Math.floor(min); max = Math.ceil(max); }
    if (min === max) { min -= 1; max += 1; }
    const y = (i: number) => bottom - (value(i) - min) / (max - min) * (bottom - top);
    const paths = curves.map(curve =>
    {
      let move = true;
      return curve.samples.map(([v, i]) =>
      {
        if (!Number.isFinite(y(i))) { move = true; return ""; }
        const segment = (move ? "M" : "L") + x(v).toFixed(2) + " " + y(i).toFixed(2);
        move = false;
        return segment;
      }).join("");
    });
    return { paths, min, max, y };
  }, [curves, log, low, high]);
  const biasLabel = (index: number) => (mode === "output" ? "IB " : "VCE ") +
    readingText(biases[index], mode === "output" ? "A" : "V");

  type PlotCommand = { type: "LogCommand"; enabled: boolean } | { type: "ExportCommand" }
    | { type: "BiasCommand" | "InspectCommand"; index: number };
  function send(command: PlotCommand)
  {
    switch (command.type)
    {
      case "LogCommand": scale(command.enabled); break;
      case "ExportCommand": exportSweep(capture); break;
      case "BiasCommand": select(command.index); break;
      case "InspectCommand": inspect(command.index); break;
    }
  }
  const graph = chart && {
    label: current + " versus " + vx + " at " + temperaturesC.join(", ") + " °C",
    grid: Array.from({ length: 6 }, (_, index) =>
    {
      const f = index / 5;
      const v = low + f * (high - low);
      const a = chart.min + f * (chart.max - chart.min);
      return { x: x(v), y: bottom - f * (bottom - top),
        current: quantity(log ? 10 ** a : a, "A", 3), voltage: quantity(v, "V", 3) };
    }),
    lines: curves.map((curve, i) => ({ path: chart.paths[i], selected: selected.includes(curve),
      color: colors[temperaturesC.indexOf(curve.temperatureC)],
      stroke: curve.bias === null ? "" : strokes[biases.indexOf(curve.bias)] })),
    x: x(voltage),
  };
  const rows = selected.map(c => {
    const sample = c.samples[cursor][1];
    const y = chart?.y(sample);
    return { temperature: c.temperatureC, color: colors[temperaturesC.indexOf(c.temperatureC)],
      current: readingText(sample, "A"), delta: readingText(sample - reference, "A"), y: Number.isFinite(y) ? y : null };
  });
  // Resolve the pointer against the SVG's actual screen transform, including desktop zoom.
  return <div style={{ display: "contents" }} onPointerMoveCapture={event =>
  {
    const svg = (event.target as Element).closest<SVGSVGElement>(".dmm-plot > svg");
    const transform = svg?.getScreenCTM();
    if (!svg || !transform) { return; }
    const point = svg.createSVGPoint();
    point.x = event.clientX; point.y = event.clientY;
    const f = Math.max(0, Math.min(1, (point.matrixTransform(transform.inverse()).x - left) / (right - left)));
    inspect(Math.round((points - 1) * (stopV > startV ? f : 1 - f)));
  }}>
    <Rsx view="CharacteristicPlot" send={send} snapshot={{
      log, current, vx, graph, rows, bias, points, cursor, voltage: readingText(voltage, "V"),
      reference: selected[0].temperatureC, biases: biases.map((_, i) => [biasLabel(i), strokes[i]]),
    }} />
  </div>;
}
