import { EquationMetrics, equation_strings, layout_equation, validate_equation_style } from "../wasm.ts";
import type { EquationFontFamily, EquationLayout, EquationText, FontBox, FontMeasurement, TextProbe } from "./types.ts";

export function equationFont(sample: FontBox, probes: TextProbe[]) {
  const metrics = new EquationMetrics(JSON.stringify(sample), JSON.stringify(probes));
  const height = metrics.height();
  return {
    baseline: metrics.baseline(),
    measure: (text: string): FontMeasurement => ({ width: metrics.width(text), height }),
  };
}

export function equationStrings(content: EquationText): string[] {
  return JSON.parse(equation_strings(JSON.stringify(content.lines)));
}

export function validateEquationStyle({ lines: _, ...style }: EquationText): void {
  validate_equation_style(JSON.stringify(style));
}

export function layoutEquation(
  { lines, ...style }: EquationText,
  measure: (text: string, scale: number, font?: EquationFontFamily) => FontMeasurement,
): EquationLayout {
  return JSON.parse(layout_equation(JSON.stringify(style), JSON.stringify(lines), measure));
}
