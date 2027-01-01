import { equation_probes, ScaledMetrics } from "../wasm.ts";
import type { EquationFontFamily, EquationText, FontBox, TextProbe } from "./types.ts";

export interface EquationProbe { text: string; scale: number; font?: EquationFontFamily }
export interface ScaledFontBox extends FontBox { scale: number; font?: EquationFontFamily }
export interface ScaledTextProbe extends TextProbe { scale: number; font?: EquationFontFamily }

export function equationProbes({ lines, ...style }: EquationText): EquationProbe[] {
  return JSON.parse(equation_probes(JSON.stringify(style), JSON.stringify(lines)));
}

export function equationFonts(samples: ScaledFontBox[], probes: ScaledTextProbe[]) {
  const fonts = new ScaledMetrics(JSON.stringify(samples), JSON.stringify(probes));
  return {
    baseline: (scale: number, family?: EquationFontFamily) => fonts.baseline(scale, family === "Symbol"),
    measure(text: string, scale: number, family?: EquationFontFamily) {
      const [width, height] = fonts.measure(text, scale, family === "Symbol");
      return { width, height };
    },
  };
}
