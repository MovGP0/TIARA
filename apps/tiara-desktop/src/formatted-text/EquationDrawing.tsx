import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { layoutEquation } from "./layout";
import { equationFonts, equationProbes } from "./probes";
import { ensureEquationFonts } from "./font-runtime";
import type { LoadedSymbolFont } from "./symbol-font";
import type { ScaledFontBox, ScaledTextProbe } from "./probes";
import type { EquationFontFamily, EquationLayout, EquationText } from "./types";

interface TextFont
{
  family: string;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  strikeout: boolean;
  color: string | null;
}
interface Props
{
  content: EquationText;
  font?: TextFont;
  selected?: boolean;
  onPending?: () => void;
  onLayout?: (layout?: EquationLayout, lineHeight?: number) => void;
  onLink?: (destination: string) => void;
}
interface Measured
{
  source: EquationText;
  font?: TextFont;
  layout?: EquationLayout;
  lineHeight?: number;
  error?: string;
  baseline?: (scale: number, font?: EquationFontFamily) => number;
}

/** SVG probes and output use the same font and exact text, including whitespace. */
export function EquationDrawing({ content, font: textFont, selected = false, onPending, onLayout, onLink }: Props)
{
  const ref = useRef<SVGGElement>(null);
  const [measured, setMeasured] = useState<Measured>();
  const ready = measured?.source === content && measured.font === textFont;
  const probePlan = equationProbes(content);
  const [symbol, setSymbol] = useState<{ source: EquationText; face?: LoadedSymbolFont; error?: string }>();
  const fontReady = !probePlan.some((probe) => probe.font === "Symbol") || symbol?.source === content;
  useEffect(() =>
  {
    let active = true;
    void ensureEquationFonts(content).then((face) =>
    {
      if (active)
      {
        setSymbol({ source: content, face });
      }
    }).catch((reason) =>
    {
      if (active)
      {
        setSymbol({ source: content, error: String(reason) });
      }
    });
    return () => { active = false; };
  }, [content]);
  useEffect(() =>
  {
    let active = true;
    const invalidate = () =>
    {
      if (active)
      {
        setMeasured(undefined);
      }
    };
    void document.fonts.ready.then(invalidate);
    document.fonts.addEventListener("loading", invalidate);
    document.fonts.addEventListener("loadingdone", invalidate);
    return () =>
    {
      active = false;
      document.fonts.removeEventListener("loading", invalidate);
      document.fonts.removeEventListener("loadingdone", invalidate);
    };
  }, []);
  useLayoutEffect(() =>
  {
    if (ready)
    {
      return;
    }
    let active = true;
    let frame = 0;
    onPending?.();
    if (symbol?.source === content && symbol.error)
    {
      setMeasured({ source: content, font: textFont, error: symbol.error });
      return;
    }
    if (!fontReady)
    {
      return;
    }
    function measure()
    {
      if (!active || !ref.current)
      {
        return;
      }
      try
      {
        const sample = ref.current.querySelector<SVGTextElement>('[data-equation-sample][data-equation-scale="1"]');
        const sampleBox = sample?.getBBox();
        // A newly mounted dialog can still be closed during child layout effects.
        // Wait for a real SVG font box instead of caching zero-width measurements.
        if (!sampleBox || sampleBox.height <= 0 || document.fonts.status === "loading")
        {
          frame = requestAnimationFrame(measure);
          return;
        }
        const samples: ScaledFontBox[] = [];
        for (const probe of ref.current.querySelectorAll<SVGTextElement>("[data-equation-sample]"))
        {
          const box = probe.getBBox();
          samples.push({ scale: Number(probe.dataset.equationScale), font: probe.dataset.equationFont as EquationFontFamily, top: box.y, bottom: box.y + box.height });
        }
        const probes: ScaledTextProbe[] = [];
        for (const probe of ref.current.querySelectorAll<SVGTextElement>("[data-equation-probe]"))
        {
          const box = probe.getBBox();
          probes.push({ scale: Number(probe.dataset.equationScale), font: probe.dataset.equationFont as EquationFontFamily, text: probe.dataset.equationSource ?? "", width: probe.getComputedTextLength(), top: box.y, bottom: box.y + box.height });
        }
        const font = equationFonts(samples, probes);
        const layout = layoutEquation(content, font.measure);
        setMeasured({ source: content, font: textFont, layout, lineHeight: font.measure("", 1).height, baseline: font.baseline });
      }
      catch (reason)
      {
        setMeasured({ source: content, font: textFont, error: String(reason) });
      }
    }
    measure();
    return () =>
    {
      active = false;
      cancelAnimationFrame(frame);
    };
  }, [content, textFont, ready, fontReady, symbol, onPending]);
  useLayoutEffect(() =>
  {
    if (ready)
    {
      onLayout?.(measured?.layout, measured?.lineHeight);
    }
  }, [ready, measured, onLayout]);

  const textStyle = { fontFamily: textFont?.family ?? "Arial, sans-serif", fontSize: 11,
    fontStyle: textFont?.italic ? "italic" : "normal", fontWeight: textFont?.bold ? "bold" : "normal",
    textDecoration: [textFont?.underline ? "underline" : "", textFont?.strikeout ? "line-through" : ""].join(" ").trim() || "none",
    whiteSpace: "pre" as const, stroke: "none", fill: "currentColor" };
  const face = symbol?.source === content ? symbol.face : undefined;
  const family = (font?: EquationFontFamily) => font === "Symbol" ? face?.cssFamily : textStyle.fontFamily;
  const glyphs = (text: string, font?: EquationFontFamily) => font === "Symbol" ? face?.encode(text) : text;
  return <g ref={ref} data-equation-text data-equation-error={ready ? measured?.error : undefined} visibility={ready ? undefined : "hidden"}
    style={{ color: selected ? "var(--accent-bright)" : textFont ? textFont.color ?? "var(--text, currentColor)" : "var(--symbol, currentColor)" }}>
    {!ready ? <>
      {fontReady && probePlan.map((probe, index) => <text key={index} data-equation-sample={probe.text ? undefined : true}
        data-equation-probe={probe.text ? true : undefined} data-equation-scale={probe.scale}
        data-equation-font={probe.font ?? "Text"} data-equation-source={probe.text}
        style={{ ...textStyle, fontFamily: family(probe.font), fontSize: 11 * probe.scale }}>{probe.text ? glyphs(probe.text, probe.font) : probe.font === "Symbol" ? face?.sample : "Mgj"}</text>)}
    </> : measured?.error ? <text data-annotation-hit style={textStyle}>{measured.error}</text> : <>
      {measured?.layout?.runs.map((run, index) => <text key={index} x={run.x} y={run.y + (measured.baseline?.(run.scale ?? 1, run.font) ?? 0)} dominantBaseline="alphabetic"
        data-annotation-hit style={{ ...textStyle, fontFamily: family(run.font), fontSize: 11 * (run.scale ?? 1),
          textDecoration: run.underlined ? (textFont?.strikeout ? "underline line-through" : "underline") : textStyle.textDecoration }}>{glyphs(run.text, run.font)}</text>)}
      {measured?.layout?.bars.map((bar, index) => <g key={index}>
        <line x1={bar.x} y1={bar.y} x2={bar.x + bar.width} y2={bar.y} stroke="currentColor" strokeWidth={1} />
        <line data-annotation-hit x1={bar.x} y1={bar.y} x2={bar.x + bar.width} y2={bar.y} stroke="transparent" strokeWidth={6} />
      </g>)}
      {onLink && measured?.layout?.links.map((link, index) => <rect key={index} data-equation-link
        x={link.x} y={link.y} width={link.width} height={link.height} fill="transparent" stroke="none" pointerEvents="all"
        role="link" tabIndex={0} aria-label={link.label}
        onClick={(event) => { if (event.detail <= 1) { onLink(link.destination); } }}
        onKeyDown={(event) =>
        {
          if (event.key === "Enter") { event.preventDefault(); event.stopPropagation(); if (!event.repeat) { onLink(link.destination); } }
        }} />)}
      {!measured?.layout?.width && <rect data-annotation-hit width={11} height={measured?.layout?.height || 11} fill="transparent" stroke="none" />}
    </>}
  </g>;
}
