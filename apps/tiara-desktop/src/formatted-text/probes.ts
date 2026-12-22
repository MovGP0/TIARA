import { equationFont, validateEquationStyle } from "./layout.ts";
import type { EquationFontFamily, EquationNode, EquationText, FontBox, TextProbe } from "./types.ts";

export interface EquationProbe
{
  text: string;
  scale: number;
  font?: EquationFontFamily;
}
export interface ScaledFontBox extends FontBox
{
  scale: number;
  font?: EquationFontFamily;
}
export interface ScaledTextProbe extends TextProbe
{
  scale: number;
  font?: EquationFontFamily;
}

/** Empty strings request a font envelope; each other pair requests exact glyph metrics. */
export function equationProbes(content: EquationText): EquationProbe[]
{
  validateEquationStyle(content);
  const probes = new Map<string, EquationProbe>();
  function add(text: string, scale: number, font: EquationFontFamily)
  {
    if (!Number.isFinite(scale) || scale <= 0)
    {
      throw new Error("The formatted text font measurement exceeds the supported scale.");
    }
    probes.set(JSON.stringify([font, scale, text]), { text, scale, ...(font === "Text" ? {} : { font }) });
  }
  function collect(nodes: EquationNode[], scale: number, font: EquationFontFamily)
  {
    add("", scale, font);
    for (const node of nodes)
    {
      if (node.type === "text")
      {
        add(node.value, scale, font);
      }
      else if (node.type === "fraction")
      {
        collect(node.numerator, scale, font);
        collect(node.denominator, scale, font);
      }
      else if (node.type === "exponent")
      {
        collect(node.base, scale, font);
        collect(node.exponent, scale * content.exponentSize, font);
      }
      else if (node.type === "index")
      {
        collect(node.base, scale, font);
        collect(node.index, scale * content.indexSize, font);
      }
      else if (node.type === "overlay")
      {
        collect(node.base, scale, font);
        collect(node.accent, scale, font);
      }
      else if (node.type === "symbol")
      {
        collect(node.content, scale, "Symbol");
      }
      else if (node.type === "anchor")
      {
        collect(node.caption, scale, font);
      }
      else
      {
        throw new Error("This formatted text command is not supported.");
      }
    }
  }
  add("", 1, "Text");
  content.lines.forEach((line) => collect(line, 1, "Text"));
  return [...probes.values()];
}

function key(scale: number, font: EquationFontFamily = "Text"): string
{
  return JSON.stringify([font, scale]);
}

/** Keep each actual font-size measurement separate, including its Unicode envelope. */
export function equationFonts(samples: ScaledFontBox[], probes: ScaledTextProbe[])
{
  const fonts = new Map<string, ReturnType<typeof equationFont>>();
  for (const sample of samples)
  {
    if (!Number.isFinite(sample.scale) || sample.scale <= 0 || fonts.has(key(sample.scale, sample.font)))
    {
      throw new Error("The formatted text font measurement scale is invalid.");
    }
    fonts.set(key(sample.scale, sample.font), equationFont(sample, probes.filter((probe) => key(probe.scale, probe.font) === key(sample.scale, sample.font))));
  }
  if (probes.some((probe) => !fonts.has(key(probe.scale, probe.font))))
  {
    throw new Error("The formatted text font measurement sample is unavailable.");
  }
  function font(scale: number, family: EquationFontFamily = "Text")
  {
    const measured = fonts.get(key(scale, family));
    if (!measured)
    {
      throw new Error("The formatted text font measurement scale is unavailable.");
    }
    return measured;
  }
  return { baseline: (scale: number, family: EquationFontFamily = "Text") => font(scale, family).baseline, measure: (text: string, scale: number, family: EquationFontFamily = "Text") => font(scale, family).measure(text) };
}
