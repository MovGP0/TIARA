import type { EquationFontFamily, EquationLayout, EquationNode, EquationText, FontBox, FontMeasurement, TextProbe } from "./types.ts";

interface Box extends EquationLayout
{
  above: number;
}

/** Allocate the complete measured glyph envelope around an alphabetic baseline. */
export function equationFont(sample: FontBox, probes: TextProbe[]): { baseline: number; measure: (text: string) => FontMeasurement }
{
  if (![sample.top, sample.bottom].every(Number.isFinite) || sample.bottom <= sample.top)
  {
    throw new Error("The formatted text font measurement is not ready.");
  }
  let above = Math.max(0, -sample.top);
  let below = Math.max(0, sample.bottom);
  const widths = new Map<string, number>([["", 0]]);
  for (const probe of probes)
  {
    if (![probe.width, probe.top, probe.bottom].every(Number.isFinite) || probe.width < 0 || probe.bottom < probe.top)
    {
      throw new Error("The formatted text font measurement is invalid.");
    }
    above = Math.max(above, -probe.top);
    below = Math.max(below, probe.bottom);
    widths.set(probe.text, probe.width);
  }
  return { baseline: above, measure: (text) =>
  {
    const width = widths.get(text);
    if (width === undefined)
    {
      throw new Error("The formatted text font measurement is unavailable.");
    }
    return { width, height: above + below };
  } };
}

/** Collect exact SVG probe strings, including spaces, with no markup interpretation. */
export function equationStrings(content: EquationText): string[]
{
  const values = new Set<string>();
  function collect(nodes: EquationNode[])
  {
    for (const node of nodes)
    {
      if (node.type === "text")
      {
        if (node.value)
        {
          values.add(node.value);
        }
      }
      else if (node.type === "fraction")
      {
        collect(node.numerator);
        collect(node.denominator);
      }
      else if (node.type === "exponent")
      {
        collect(node.base);
        collect(node.exponent);
      }
      else if (node.type === "index")
      {
        collect(node.base);
        collect(node.index);
      }
      else if (node.type === "overlay")
      {
        collect(node.base);
        collect(node.accent);
      }
      else if (node.type === "symbol")
      {
        collect(node.content);
      }
      else if (node.type === "anchor")
      {
        collect(node.caption);
      }
      else
      {
        throw new Error("This formatted text command is not supported.");
      }
    }
  }
  content.lines.forEach(collect);
  return [...values];
}

export function validateEquationStyle(content: EquationText): void
{
  if (!Number.isFinite(content.fractionDistance) || content.fractionDistance < 0 || !Number.isFinite(content.lineHeight) || content.lineHeight <= 0 ||
    !Number.isFinite(content.exponentSize) || content.exponentSize <= 0 || !Number.isFinite(content.exponentOverlap) || content.exponentOverlap < 0 ||
    !Number.isFinite(content.indexSize) || content.indexSize <= 0 || !Number.isFinite(content.indexOverlap) || content.indexOverlap < 0 ||
    !Number.isFinite(content.specialOverlap) || content.specialOverlap < 0)
  {
    throw new Error("The formatted text style is invalid.");
  }
}

/** Recovered fraction and script relationships, using measured font dimensions. */
export function layoutEquation(content: EquationText, measure: (text: string, scale: number, font?: EquationFontFamily) => FontMeasurement): EquationLayout
{
  validateEquationStyle(content);
  function metric(text: string, scale: number, font: EquationFontFamily): FontMeasurement
  {
    const measured = measure(text, scale, font);
    if (!Number.isFinite(measured.width) || measured.width < 0 || !Number.isFinite(measured.height) || measured.height <= 0)
    {
      throw new Error("The formatted text font measurement is invalid.");
    }
    return measured;
  }
  function moved(box: EquationLayout, x: number, y: number): EquationLayout
  {
    return { width: box.width, height: box.height,
      runs: box.runs.map((run) => ({ ...run, x: run.x + x, y: run.y + y })),
      bars: box.bars.map((bar) => ({ ...bar, x: bar.x + x, y: bar.y + y })),
      links: box.links.map((link) => ({ ...link, x: link.x + x, y: link.y + y })) };
  }
  function nodeBox(node: EquationNode, scale: number, font: EquationFontFamily): Box
  {
    if (node.type === "text")
    {
      const size = metric(node.value, scale, font);
      return { ...size, above: size.height / 2, runs: [{ x: 0, y: 0, text: node.value, ...(scale === 1 ? {} : { scale }), ...(font === "Text" ? {} : { font }) }], bars: [], links: [] };
    }
    if (node.type === "symbol")
    {
      return row(node.content, scale, "Symbol");
    }
    if (node.type === "anchor")
    {
      const caption = row(node.caption, scale, font);
      const label = caption.runs.map((run) => run.text).join("").trim();
      if (!caption.width || !label) { return caption; }
      return { ...caption, runs: caption.runs.map((run) => ({ ...run, underlined: true })),
        links: [{ x: 0, y: 0, width: caption.width, height: caption.height, label, destination: node.destination }, ...caption.links] };
    }
    if (node.type === "overlay")
    {
      const base = row(node.base, scale, font);
      const accent = row(node.accent, scale, font);
      const width = Math.max(base.width, accent.width);
      const top = content.specialOverlap * base.height - accent.height;
      const origin = Math.min(0, top);
      const baseDrawing = moved(base, (width - base.width) / 2, -origin);
      const accentDrawing = moved(accent, (width - accent.width) / 2, top - origin);
      return { width, height: Math.max(base.height, top + accent.height) - origin, above: base.above - origin,
        runs: [...baseDrawing.runs, ...accentDrawing.runs], bars: [...baseDrawing.bars, ...accentDrawing.bars],
        links: [...baseDrawing.links, ...accentDrawing.links] };
    }
    if (node.type === "exponent" || node.type === "index")
    {
      const base = row(node.base, scale, font);
      const script = row(node.type === "exponent" ? node.exponent : node.index, scale * (node.type === "exponent" ? content.exponentSize : content.indexSize), font);
      const top = node.type === "exponent" ? content.exponentOverlap * base.height - script.height : (1 - content.indexOverlap) * base.height;
      const origin = Math.min(0, top);
      const scriptDrawing = moved(script, base.width, top - origin);
      const normal = moved(base, 0, -origin);
      return { width: base.width + script.width, height: Math.max(base.height, top + script.height) - origin, above: base.above - origin,
        runs: [...normal.runs, ...scriptDrawing.runs], bars: [...normal.bars, ...scriptDrawing.bars],
        links: [...normal.links, ...scriptDrawing.links] };
    }
    if (node.type !== "fraction")
    {
      throw new Error("This formatted text command is not supported.");
    }
    const numerator = row(node.numerator, scale, font);
    const denominator = row(node.denominator, scale, font);
    const gap = content.fractionDistance * metric("", scale, font).height;
    const width = Math.max(numerator.width, denominator.width);
    const top = moved(numerator, (width - numerator.width) / 2, 0);
    const bottom = moved(denominator, (width - denominator.width) / 2, numerator.height + gap);
    const above = numerator.height + gap / 2;
    return { width, height: numerator.height + gap + denominator.height, above,
      runs: [...top.runs, ...bottom.runs], bars: [...top.bars, ...bottom.bars, { x: 0, y: above, width }],
      links: [...top.links, ...bottom.links] };
  }
  function row(nodes: EquationNode[], scale: number, font: EquationFontFamily): Box
  {
    const base = metric("", scale, font);
    const boxes = nodes.map((node) => nodeBox(node, scale, font));
    const above = Math.max(base.height / 2, ...boxes.map((box) => box.above));
    const below = Math.max(base.height / 2, ...boxes.map((box) => box.height - box.above));
    const result: Box = { width: 0, height: above + below, above, runs: [], bars: [], links: [] };
    for (const box of boxes)
    {
      const next = moved(box, result.width, above - box.above);
      result.runs.push(...next.runs);
      result.bars.push(...next.bars);
      result.links.push(...next.links);
      result.width += box.width;
    }
    return result;
  }
  const result: EquationLayout = { width: 0, height: 0, runs: [], bars: [], links: [] };
  let y = 0;
  for (const line of content.lines)
  {
    const box = row(line, 1, "Text");
    const next = moved(box, 0, y);
    result.width = Math.max(result.width, box.width);
    result.height = Math.max(result.height, y + box.height);
    result.runs.push(...next.runs);
    result.bars.push(...next.bars);
    result.links.push(...next.links);
    y += box.height * content.lineHeight;
  }
  if (![result.width, result.height, ...result.runs.flatMap((run) => [run.x, run.y]), ...result.bars.flatMap((bar) => [bar.x, bar.y, bar.width])].every(Number.isFinite))
  {
    throw new Error("The formatted text measurement exceeds the supported layout.");
  }
  return result;
}
