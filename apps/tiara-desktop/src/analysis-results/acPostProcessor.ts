import type { AnalysisRun, CurveDefinition, PostProcessor } from "../analysis";
import type { CurvePreview } from "../bridge";

export type Signal = { name: string; title: string; definition?: CurveDefinition; acInput?: boolean };

// Keep diagram indexes for Show. Formula references use the captured complex
// signal names even if a legend was renamed or the active plot is Nyquist.
export function acInputs(labels: Signal[], signals: NonNullable<PostProcessor["acSignals"]>, definitions: CurveDefinition[])
{
  const saved = new Map(definitions.map(item => [item.name.toLowerCase(), item]));
  const index = new Map(labels.map(({ name }, i) => [name, i]));
  const list = [...labels];
  for (const { name, unit, complex } of signals)
  {
    const key = name.toLowerCase();
    const definition = saved.get(key);
    const row = definition ? undefined : index.get(name);
    const title = row == null || labels[row].title === name ? name : labels[row].title + " (" + name + ")";
    const suffix = [complex ? "complex" : "real", unit].filter(Boolean).join(" ");
    list[row ?? list.length] = { name, title: title + " · " + suffix, definition, acInput: true };
    saved.delete(key);
  }
  for (const definition of saved.values())
  {
    list.push({ name: definition.name, title: definition.name + " · unavailable", definition });
  }
  return list;
}

export const acFunctions = ["+", "-", "*", "/", "^", "mag", "phase", "real", "imag", "conj", "db",
  "abs", "sqrt", "exp", "ln", "log10", "sin", "cos", "tan", "atan", "arc",
  "radtodeg", "degtorad", "frequency", "pi", "j"];

export function acPreview(source: AnalysisRun, name: string, preview: CurvePreview): AnalysisRun
{
  const { points, unit, imaginary } = preview;
  const xLabel = "Frequency [Hz]";
  const yLabel = unit ? name + " [" + unit + "]" : name;
  const logarithmic = preview.logarithmic ?? source.plots?.some(plot => plot.xLabel === xLabel && plot.logarithmic) ?? false;
  const curves = [{ name: imaginary ? `Real(${name})` : name, points }];
  if (imaginary)
  {
    curves.push({ name: `Imag(${name})`, points: points.map(([hz], i) => [hz, imaginary[i]]) });
  }
  return {
    title: "Preview", engine: source.engine, summary: "", domain: "frequency",
    plots: [{ title: "AC preview", xLabel, yLabel, logarithmic, frequencyTicks: true, curves }],
    table: { columns: [xLabel, ...curves.map(curve => curve.name)],
      rows: imaginary ? points.map(([hz, re], i) => [hz, re, imaginary[i]]) : points },
  };
}
