import { useState } from "react";
import { Dial } from "../controls/Dial";
import { Rsx } from "../Rsx";
import { readingText } from "../controls/units";
import type { Spectrum, SpectrumMeasure } from "../spectrumTypes";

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
  type MeasureCommand = {type:"apply"} | {type:"kind"; value:SpectrumMeasure["kind"]};
  return <Rsx view="SpectrumMeasurement" snapshot={{kind, tracking, center: hz((startHz + stopHz) / 2)}}
    send={(cmd: MeasureCommand) => cmd.type === "apply" ? submit() : setKind(cmd.value)} slots={{dials: <>
    {(kind === "channel" || kind === "adjacent") && <>
      <Dial label="Channel width" unit="Hz" min={1} max={1.5e9} coarse={2} fine={1.01}
        logarithmic value={widthHz} onChange={width} />
    </>}
    {kind === "adjacent" && <>
      <Dial label="Adjacent width" unit="Hz" min={1} max={1.5e9} coarse={2} fine={1.01}
        logarithmic value={adjacentHz} onChange={adjacent} />
      <Dial label="Channel spacing" unit="Hz" min={1} max={1.5e9} coarse={2} fine={1.01}
        logarithmic value={spacingHz} onChange={spacing} />
    </>}
    {kind === "occupied" && <>
      <Dial label="Occupied power (%)" unit="" min={1} max={99.99} coarse={1} fine={0.01}
        value={percent} onChange={ratio} />
    </>}
    </>}} />;
}

export function measurementReading(panel: Spectrum)
{
  const { measure, measurement } = panel;
  if (!measure || measure.kind === "off" || panel.settings.tracking) { return null; }
  const title = measure.kind === "occupied" ? "Occupied bandwidth · " + measure.percent + "%" :
    (measure.kind === "channel" ? "Channel power" : "Adjacent channels") + " · " + hz(measure.widthHz);
  if (!measurement) { return { title }; }
  const kind = measurement.kind;
  switch (kind) {
    case "unresolved": return {title, result: measurement};
    case "channel": return {title, result: {kind,
      power: level(measurement.powerDbm, "dBm"), density: level(measurement.densityDbmHz, "dBm/Hz")}};
    case "adjacent": return {title, result: {kind, power: level(measurement.powerDbm, "dBm"),
      spacing: measure.kind === "adjacent" ? hz(measure.adjacentHz) + " wide · ±" + hz(measure.spacingHz) : null,
      lower: [level(measurement.lowerDbm, "dBm"), level(measurement.lowerDbc, "dBc")],
      upper: [level(measurement.upperDbm, "dBm"), level(measurement.upperDbc, "dBc")]}};
    case "occupied": return {title, result: {kind, width: hz(measurement.widthHz), error: hz(measurement.errorHz),
      lower: hz(measurement.lowerHz), upper: hz(measurement.upperHz)}};
  }
}

export function measurementBands({ panel, start, stop }: { panel: Spectrum; start: number; stop: number })
{
  const { settings, measure, measurement } = panel;
  if (!measure || settings.tracking || stop <= start) { return []; }
  const center = (settings.startHz + settings.stopHz) / 2;
  const x = (hz: number) => 1000 * (hz - start) / (stop - start);
  function band(at: number, width: number, color = "#72ddff")
  {
    return { x: x(at - width / 2), width: 1000 * width / (stop - start), color };
  }
  if (measure.kind === "channel") { return [band(center, measure.widthHz)]; }
  if (measure.kind === "adjacent")
  {
    return [band(center, measure.widthHz),
      band(center - measure.spacingHz, measure.adjacentHz, "#ebbaff"),
      band(center + measure.spacingHz, measure.adjacentHz, "#ebbaff")];
  }
  return measurement?.kind === "occupied" ? [band((measurement.lowerHz + measurement.upperHz) / 2, measurement.widthHz)] : [];
}
