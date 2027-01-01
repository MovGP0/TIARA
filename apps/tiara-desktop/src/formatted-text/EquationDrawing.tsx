import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { EquationSvg, measure_equation_svg } from "../wasm.ts";
import { equationProbes } from "./probes";
import { ensureEquationFonts } from "./font-runtime";
import type { LoadedSymbolFont } from "./symbol-font";
import type { EquationLayout, EquationText } from "./types";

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
interface Measurement { layout: EquationLayout; lineHeight: number }
type EquationEvent = "LayoutEvent" | { LinkEvent: string };

export function EquationDrawing({ content, font, selected, onPending, onLayout, onLink }: Props) {
  const ref = useRef<SVGGElement>(null);
  const [revision, invalidate] = useState(0);
  // Selection responses clone the sheet. Keep the SVG hit target mounted
  // between the two clicks of a double-click when its contents are identical.
  const signature = useMemo(() => JSON.stringify([content, font]), [content, font]);
  const [settled, settle] = useState<{ signature: string; revision: number; output?: Measurement; error?: string }>();
  const ready = settled?.signature === signature && settled.revision === revision;
  const callbacks = useRef({ onPending, onLink });
  useLayoutEffect(() => { callbacks.current = { onPending, onLink }; });
  // A pending selection briefly disables links. Refresh only the hit areas
  // so text stays mounted and measured while the response is in flight.
  const refreshLinks = useRef<(() => void) | null>(null);
  const links = !!onLink;
  useLayoutEffect(() => refreshLinks.current?.(), [links]);

  useEffect(() => {
    const refresh = () => invalidate(value => value + 1);
    document.fonts.addEventListener("loading", refresh);
    document.fonts.addEventListener("loadingdone", refresh);
    return () => {
      document.fonts.removeEventListener("loading", refresh);
      document.fonts.removeEventListener("loadingdone", refresh);
    };
  }, []);

  useLayoutEffect(() => {
    const root = ref.current!;
    const { lines, ...style } = content;
    const source = JSON.stringify(lines);
    const settings = JSON.stringify(style);
    let active = true;
    let frame = 0;
    let view: EquationSvg | undefined;
    let output: Measurement | undefined;
    let error: string | undefined;
    callbacks.current.onPending?.();

    function send(json: string) {
      if (!active) return;
      const event: EquationEvent = JSON.parse(json);
      if (event === "LayoutEvent") settle({ signature, revision, output, error });
      else callbacks.current.onLink?.(event.LinkEvent);
    }
    function fail(reason: unknown) {
      if (!active) return;
      error = String(reason);
      const snapshot = JSON.stringify({ font, probes: [], links: false, error });
      if (view) view.update(snapshot);
      else view = new EquationSvg(root, snapshot, send);
    }
    function mount(face?: LoadedSymbolFont) {
      if (!active) return;
      const probes = equationProbes(content).map(probe => probe.font === "Symbol" && face
        ? { ...probe, encoded: probe.text ? face.encode(probe.text) : face.sample } : probe);
      const snapshot = { font, probes, links: !!callbacks.current.onLink, symbolFamily: face?.cssFamily };
      view = new EquationSvg(root, JSON.stringify(snapshot), send);
      function measure() {
        if (!active) return;
        try {
          const result = document.fonts.status === "loading" ? undefined : measure_equation_svg(root, settings, source);
          // Closed dialogs and asynchronous Dioxus mounts have no usable font box yet.
          if (!result) { frame = requestAnimationFrame(measure); return; }
          output = JSON.parse(result);
          refreshLinks.current = () => {
            view!.update(JSON.stringify({ ...snapshot, output, links: !!callbacks.current.onLink }));
          };
          refreshLinks.current();
        } catch (reason) { fail(reason); }
      }
      frame = requestAnimationFrame(measure);
    }
    void ensureEquationFonts(content).then(mount).catch(fail);
    return () => { active = false; refreshLinks.current = null; cancelAnimationFrame(frame); view?.free(); root.replaceChildren(); };
  }, [signature, revision]);

  useLayoutEffect(() => {
    if (ready) onLayout?.(settled.output?.layout, settled.output?.lineHeight);
  }, [ready, settled, onLayout]);

  return <g ref={ref} data-equation-text data-equation-error={ready ? settled.error : undefined}
    visibility={ready ? undefined : "hidden"}
    style={{ color: selected ? "var(--accent-bright)" : font ? font.color ?? "var(--text, currentColor)" : "var(--symbol, currentColor)" }} />;
}
