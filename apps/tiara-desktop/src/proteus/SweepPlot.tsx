import { useState } from "react";
import { engineeringReading } from "../analysis-results/axes";
import { left, Trace, usePlotSize } from "./AnalysisPlot";
import { readingText } from "../instruments/controls/units";

function sample([hz, re, im]: [number, number, number])
{
  const amplitude = Math.hypot(re, im);
  return { hz, amplitude, level: amplitude ? 20 * Math.log10(amplitude) : null,
    phase: amplitude ? Math.atan2(im, re) * 180 / Math.PI : null };
}

function degrees(v: number | null) { return v === null ? "—" : Number(v.toFixed(4)) + "°"; }
function db(v: number | null) { return v === null ? "−∞" : String(Number(v.toFixed(4))); }

export function SweepPlot({ rows, current }: { rows: [number, number, number][]; current: boolean })
{
  const [cursor, setCursor] = useState(0);
  const { panel, width, size } = usePlotSize();
  const data = rows.map(sample);
  const active = data[cursor];
  const last = rows.length - 1;
  const divisions = Math.min(4, last, Math.floor(width / 110));
  const ticks = Array.from({ length: divisions + 1 }, (_, i) => Math.round(i * last / divisions));
  const unit = current ? "dBΩ" : "dB";
  const magnitude = (value: number) => current ? engineeringReading(value, "Ω") : readingText(value, "") + " V/V";
  const cursorX = left + width * cursor / last;
  return <div className="proteus-ac-results" ref={panel}>
    <output aria-label="AC reading">
      <strong>{engineeringReading(active.hz, "Hz")}</strong>
      <span>{magnitude(active.amplitude)}</span>
      <span>{db(active.level)} {unit}</span>
      <span>{degrees(active.phase)}</span>
    </output>
    <svg role="img" aria-label="Magnitude and phase versus frequency" viewBox={"0 0 " + size + " 258"}
      onPointerDown={event =>
      {
        const transform = event.currentTarget.getScreenCTM();
        if (!transform) { return; }
        const { x } = new DOMPoint(event.clientX, event.clientY).matrixTransform(transform.inverse());
        setCursor(Math.max(0, Math.min(last, Math.round((x - left) * last / width))));
      }}>
      {ticks.map(i =>
      {
        const x = left + width * i / last;
        return <g key={i}>
          <line x1={x} x2={x} y1="30" y2="102" />
          <line x1={x} x2={x} y1="148" y2="220" />
          <text x={x} y="244" textAnchor="middle">{engineeringReading(data[i].hz, "Hz")}</text>
        </g>;
      })}
      <line className="ac-cursor" x1={cursorX} x2={cursorX} y1="30" y2="220" />
      <Trace width={width} values={data.map(p => p.level)} cursor={cursor} top={30} label={current ? "Transimpedance (dBΩ)" : "Gain (dB)"} />
      <Trace width={width} values={data.map(p => p.phase)} cursor={cursor} top={148} label="Phase (°)" phase />
    </svg>
    <input style={{ marginLeft: 100 * left / size + "%", width: 100 * width / size + "%" }}
      type="range" min="0" max={last} step="1" value={cursor} aria-label="Frequency cursor"
      aria-valuetext={engineeringReading(active.hz, "Hz")} onChange={event => setCursor(Number(event.target.value))} />
    <details>
      <summary>Samples ({rows.length})</summary>
      <div className="proteus-table">
        <table aria-label="AC samples">
          <thead><tr><th>Frequency</th><th>{current ? "Transimpedance" : "Gain"}</th><th>{unit}</th><th>Phase</th></tr></thead>
          <tbody>{data.map((p, i) => <tr key={i}>
            <td><button type="button" aria-pressed={cursor === i} onClick={() => setCursor(i)}>{engineeringReading(p.hz, "Hz")}</button></td>
            <td>{magnitude(p.amplitude)}</td><td>{db(p.level)}</td><td>{degrees(p.phase)}</td>
          </tr>)}</tbody>
        </table>
      </div>
    </details>
  </div>;
}
