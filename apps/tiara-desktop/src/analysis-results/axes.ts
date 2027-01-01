import {
  plot_axis_ticks, plot_axis_title as title, plot_default_axes, plot_digital_domain,
  plot_engineering_reading as engineeringReading, plot_font_channels, plot_font_color as fontColor,
  plot_font_style, plot_forward, plot_inverse, plot_round_limits, plot_transient_axis, plot_valid_point,
} from "../wasm.ts";
export { engineeringReading, fontColor };
import type { CSSProperties } from "react";
import type { AnalysisPlot, PlotAxesData } from "../analysis";

export type AxisKey = "x" | "y";
export interface AxisFont
{
  family: string; sizePoints: number; bold: boolean; italic: boolean;
  underline: boolean; strikeout: boolean; color: string | null;
}
export type AxisNumberFormat = "general" | "fixed" | "scientific" | "decimal" | "engineering" | "archiveScientific";
export interface AxisFormatting
{
  divisions: number; precision: number; numberFormat: AxisNumberFormat;
  divideByFactor: number; axisFont: AxisFont; numberFont: AxisFont;
}
export interface AxisPresentation extends AxisFormatting
{
  lower: number; upper: number; scale: "linear" | "logarithmic" | "decibels";
  title: string; manualScale: boolean;
}
export type AxisPair = Record<AxisKey, AxisPresentation>;

export function defaultAxes(plot: PlotAxesData): AxisPair
{
  // Only send axis metadata. A plot can contain millions of samples.
  return JSON.parse(plot_default_axes(JSON.stringify([
    { title: plot.xLabel, logarithmic: plot.logarithmic, range: plot.xRange, formatting: plot.xFormatting },
    { title: plot.yLabel, logarithmic: plot.logarithmicY, decibels: plot.decibelsY, range: plot.yRange, formatting: plot.yFormatting },
  ])));
}

const logarithmic = (axis: AxisPresentation) => axis.scale === "logarithmic";
export const forward = (value: number, axis: AxisPresentation) => plot_forward(value, logarithmic(axis));
export const inverse = (value: number, axis: AxisPresentation) => plot_inverse(value, logarithmic(axis));
export function validPoint(point: [number, number] | null, axes: AxisPair): point is [number, number]
{
  return !!point && plot_valid_point(point[0], point[1], logarithmic(axes.x), logarithmic(axes.y));
}

const pair = ([x, y]: Float64Array): [number, number] => [x, y];
export function roundLimits(low: number, high: number, axis: AxisPresentation): [number, number]
{
  return pair(plot_round_limits(low, high, axis.divisions, logarithmic(axis)));
}

export function digitalDomain(plot: AnalysisPlot, axis: AxisPresentation, adjust = false): [number, number]
{
  return pair(plot_digital_domain(JSON.stringify(plot.digital ?? []), JSON.stringify(axis), adjust));
}

export function transientAxis(axis: AxisPresentation, [low, high]: [number, number], quantity: string, unit: string): AxisPresentation
{
  const patch = plot_transient_axis(JSON.stringify(axis), low, high, quantity, unit);
  return patch ? { ...axis, ...JSON.parse(patch) } : axis;
}

export function nativeAxisTitle(axis: AxisPresentation, suffix: string | undefined, min: number, max: number)
{
  return title(JSON.stringify(axis), suffix, min, max);
}

export function axisTicks(minimum: number, maximum: number, axis: AxisPresentation, wholeNumbers = false): { fraction: number; label: string }[]
{
  return JSON.parse(plot_axis_ticks(minimum, maximum, JSON.stringify(axis), wholeNumbers));
}

export function fontStyle(font: AxisFont): CSSProperties
{
  return JSON.parse(plot_font_style(JSON.stringify(font)));
}

export function fontColorChannels(color: string | null): { rgb: string; alpha: number }
{
  return JSON.parse(plot_font_channels(color ?? undefined));
}
