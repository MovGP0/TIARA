import { useMemo, useState } from "react";
import { axes, type Capture } from "./characteristics";
import { quantity, readingText } from "./controls/units";
import { downloadCsv } from "./csv";
import { PanelKey } from "./controls/PanelControls";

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

  return <section className="dmm-plot" aria-label="Measured characteristic curves">
    <div className="dmm-trace-row">
      <strong>{log ? "|" + current + "|" : current} vs {vx}</strong>
      <label><input type="checkbox" checked={log} onChange={event => scale(event.target.checked)} /> Log |I|</label>
      <PanelKey onPress={() => exportSweep(capture)}>Export curves CSV</PanelKey>
    </div>
    {chart ? <svg viewBox="0 0 612 265" role="img" aria-label={current + " versus " + vx + " at " + temperaturesC.join(", ") + " °C"}
      onPointerMove={event =>
      {
        const point = event.currentTarget.createSVGPoint();
        point.x = event.clientX; point.y = event.clientY;
        const transform = event.currentTarget.getScreenCTM();
        if (!transform) { return; }
        const f = Math.max(0, Math.min(1, (point.matrixTransform(transform.inverse()).x - left) / (right - left)));
        inspect(Math.round((points - 1) * (stopV > startV ? f : 1 - f)));
      }}>
      {Array.from({ length: 6 }, (_, index) =>
      {
        const f = index / 5;
        const v = low + f * (high - low);
        const a = chart.min + f * (chart.max - chart.min);
        const row = bottom - f * (bottom - top);
        return <g key={index} className="dmm-graticule">
          <path d={`M${left} ${row}H${right}M${x(v)} ${top}V${bottom}`} />
          <text x={left - 10} y={row + 4} textAnchor="end">{quantity(log ? 10 ** a : a, "A", 3)}</text>
          <text x={x(v)} y={bottom + 21} textAnchor="middle">{quantity(v, "V", 3)}</text>
        </g>;
      })}
      {curves.map((curve, i) => <path key={i} d={chart.paths[i]} fill="none" strokeWidth="2"
        opacity={selected.includes(curve) ? 1 : 0.48} stroke={colors[temperaturesC.indexOf(curve.temperatureC)]}
        strokeDasharray={curve.bias === null ? "" : strokes[biases.indexOf(curve.bias)]} />)}
      <path d={`M${x(voltage)} ${top}V${bottom}`} stroke="#fff9" strokeDasharray="3 3" />
      {selected.map(c =>
      {
        const y = chart.y(c.samples[cursor][1]);
        return Number.isFinite(y) && <circle key={c.temperatureC} cx={x(voltage)} cy={y} r={4}
          fill={colors[temperaturesC.indexOf(c.temperatureC)]} stroke="#0a1a22" />;
      })}
    </svg> : <p>No nonzero currents for a logarithmic plot.</p>}
    {biases.length > 0 && <div className="dmm-trace-row" role="group" aria-label="Inspect bias">
      {biases.map((_, i) => <button key={i} type="button" onClick={() => select(i)} aria-pressed={i === bias}>
        <svg width="26" height="10" aria-hidden="true"><path d="M1 5H25" stroke="currentColor" strokeDasharray={strokes[i]} /></svg>
        {biasLabel(i)}</button>)}
    </div>}
    <label className="dmm-cursor">{vx} · {readingText(voltage, "V")}
      <input type="range" min={0} max={points - 1} value={cursor} aria-label="Curve cursor"
        aria-valuetext={readingText(voltage, "V")} onChange={event => inspect(Number(event.target.value))} />
    </label>
    <table><thead><tr><th>Junction</th><th>{current}</th><th>Δ vs {selected[0].temperatureC} °C</th></tr></thead>
      <tbody>{selected.map(c => <tr key={c.temperatureC}>
        <th style={{ color: colors[temperaturesC.indexOf(c.temperatureC)] }}>● {c.temperatureC} °C</th>
        <td>{readingText(c.samples[cursor][1], "A")}</td><td>{readingText(c.samples[cursor][1] - reference, "A")}</td>
      </tr>)}</tbody>
    </table>
  </section>;
}
