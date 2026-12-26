import { useState } from "react";
import { Dial } from "./controls/Dial";
import { PanelKey } from "./controls/PanelControls";
import { readingText } from "./controls/units";
import type { Spectrum, SpectrumMeasure } from "./spectrumTypes";

const hz = (frequency: number) => readingText(frequency, "Hz");
const level = (value: number | null, unit: string) => value === null ? "—" : Number(value.toFixed(3)) + " " + unit;

export function MeasurementControls({ panel, apply }: { panel: Spectrum; apply: (measure: SpectrumMeasure) => void })
{
  const { startHz, stopHz, tracking } = panel.settings;
  const active = panel.measure ?? { kind: "off" };
  const span = stopHz - startHz;
  const [kind, setKind] = useState(active.kind);
  const [widthHz, width] = useState("widthHz" in active ? active.widthHz : span / 5);
  const [adjacentHz, adjacent] = useState(active.kind === "adjacent" ? active.adjacentHz : span / 5);
  const [spacingHz, spacing] = useState(active.kind === "adjacent" ? active.spacingHz : span / 4);
  const [percent, ratio] = useState(active.kind === "occupied" ? active.percent : 99);
  if (tracking) { return <small>Turn off the tracking generator to measure FFT power.</small>; }
  function submit()
  {
    switch (kind)
    {
      case "channel": apply({ kind, widthHz }); break;
      case "adjacent": apply({ kind, widthHz, adjacentHz, spacingHz }); break;
      case "occupied": apply({ kind, percent }); break;
      case "off": apply({ kind }); break;
    }
  }
  return <>
    <label>Measurement<select value={kind} onChange={event => setKind(event.target.value as SpectrumMeasure["kind"])}>
      <option value="off">Off</option>
      <option value="channel">Channel power</option>
      <option value="adjacent">Adjacent channel power</option>
      <option value="occupied">Occupied bandwidth</option>
    </select></label>
    {(kind === "channel" || kind === "adjacent") && <>
      <small>Center {hz((startHz + stopHz) / 2)}</small>
      <Dial label="Channel width" unit="Hz" min={1} max={1.5e9} coarse={2} fine={1.01}
        logarithmic value={widthHz} onChange={width} />
    </>}
    {kind === "adjacent" && <>
      <Dial label="Adjacent width" unit="Hz" min={1} max={1.5e9} coarse={2} fine={1.01}
        logarithmic value={adjacentHz} onChange={adjacent} />
      <Dial label="Channel spacing" unit="Hz" min={1} max={1.5e9} coarse={2} fine={1.01}
        logarithmic value={spacingHz} onChange={spacing} />
      <small>Spacing runs from the main center to each adjacent center. Keep all three bands separate and inside the span.</small>
    </>}
    {kind === "occupied" && <>
      <Dial label="Occupied power (%)" unit="" min={1} max={99.99} coarse={1} fine={0.01}
        value={percent} onChange={ratio} />
      <small>Equal power is excluded from each end of the span, to the nearest available FFT bins.</small>
    </>}
    <PanelKey onPress={submit}>Apply measurement</PanelKey>
    <small>Uses the latest FFT before detector, VBW and Max hold. Select Off and apply to remove the measurement.</small>
  </>;
}

export function MeasurementReading({ panel }: { panel: Spectrum })
{
  const { measure, measurement: result } = panel;
  if (!measure || measure.kind === "off" || panel.settings.tracking) { return null; }
  return <section aria-label="FFT measurement" style={{ borderTop: "1px solid #536a79", paddingTop: 6 }}>
    <div className="receiver-row">
      <b>{measure.kind === "occupied" ? "Occupied bandwidth · " + measure.percent + "%" :
        (measure.kind === "channel" ? "Channel power" : "Adjacent channels") + " · " + hz(measure.widthHz)}</b>
      <span>{result ? "Latest FFT" : "Awaiting sweep"}</span>
    </div>
    {result?.kind === "unresolved" && <span role="alert">{result.reason}</span>}
    {result?.kind === "channel" && <div className="receiver-row">
      <strong>Power {level(result.powerDbm, "dBm")}</strong><span>Density {level(result.densityDbmHz, "dBm/Hz")}</span>
    </div>}
    {result?.kind === "adjacent" && <>
      <div className="receiver-row"><strong>Main {level(result.powerDbm, "dBm")}</strong>
        {measure.kind === "adjacent" && <span>{hz(measure.adjacentHz)} wide · ±{hz(measure.spacingHz)}</span>}
      </div>
      <div className="receiver-row"><em>Lower {level(result.lowerDbm, "dBm")}</em><span>{level(result.lowerDbc, "dBc")}</span></div>
      <div className="receiver-row"><em>Upper {level(result.upperDbm, "dBm")}</em><span>{level(result.upperDbc, "dBc")}</span></div>
    </>}
    {result?.kind === "occupied" && <>
      <div className="receiver-row"><strong>Width {hz(result.widthHz)}</strong><span>Frequency error {hz(result.errorHz)}</span></div>
      <div>{hz(result.lowerHz)} – {hz(result.upperHz)}</div>
    </>}
  </section>;
}

export function MeasurementBands({ panel, start, stop }: { panel: Spectrum; start: number; stop: number })
{
  const { settings, measure, measurement } = panel;
  if (!measure || settings.tracking || stop <= start) { return null; }
  const center = (settings.startHz + settings.stopHz) / 2;
  const x = (hz: number) => 1000 * (hz - start) / (stop - start);
  function band(at: number, width: number, color = "#72ddff")
  {
    return <rect x={x(at - width / 2)} y={0} width={1000 * width / (stop - start)} height={400}
      fill={color} fillOpacity={0.14} stroke={color} strokeOpacity={0.7} />;
  }
  if (measure.kind === "channel") { return band(center, measure.widthHz); }
  if (measure.kind === "adjacent")
  {
    return <>
      {band(center, measure.widthHz)}
      {band(center - measure.spacingHz, measure.adjacentHz, "#ebbaff")}
      {band(center + measure.spacingHz, measure.adjacentHz, "#ebbaff")}
    </>;
  }
  return measurement?.kind === "occupied" ? band((measurement.lowerHz + measurement.upperHz) / 2, measurement.widthHz) : null;
}
