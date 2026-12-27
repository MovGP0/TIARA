import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import type { CSSProperties } from "react";
import * as bridge from "../bridge";
import { PartDrawing } from "../Symbol";
import { VirtualConnections } from "../virtual-connections/VirtualConnections";
import { AnnotationDrawing } from "../AnnotationDrawing";
import { TitleBlockDrawing } from "../title-block/TitleBlock";
import { SchematicPicture } from "../SchematicPicture";
import { GRID } from "../geometry";
import { draftLayoutMatches } from "../symbolGeometry";
import { trapFocus, useModal } from "../shared/modal";
import type { DisplayOptions } from "../Schematic";
import type { Bounds } from "../types";
import type { OnSymbolBounds } from "../useSymbolBounds";
import type { OnAnnotationBounds } from "../AnnotationDrawing";
import type { PrintLayout, PrintMeasurement, PrintPreviewInfo } from "./types";
import "./print-preview.css";

/** Every sheet picture must be decoded and painted; a placeholder is never printed. */
function pictureProblem(svg: SVGSVGElement, count: number): { error: string } | "loading" | undefined
{
  const error = svg.querySelector("[data-print-picture-error]")?.getAttribute("data-print-picture-error");
  if (error) { return { error }; }
  return svg.querySelectorAll('[data-print-picture-state="ready"]').length === count ? undefined : "loading";
}

export function PrintPreviewDialog({ initial, automatic = false, onClose, display }: { initial: PrintPreviewInfo; display: DisplayOptions; automatic?: boolean; onClose: () => void })
{
  const ref = useModal("[data-print-close]");
  const title = useId();
  const paper = useRef<SVGSVGElement>(null);
  const partBounds = useRef(new Map<number, Bounds>());
  const version = useRef(0);
  const [measurement, setMeasurement] = useState(0);
  const [layout, setLayout] = useState<PrintLayout | null>(null);
  const [ready, setReady] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [status, setStatus] = useState("");
  const queue = useRef(Promise.resolve());
  const closed = useRef(false);
  const running = useRef(false);
  const automaticStarted = useRef(false);
  const printRequested = useRef(false);
  const [automaticFinished, setAutomaticFinished] = useState(false);
  const requestMeasurement = useCallback(() =>
  {
    if (closed.current) { return; }
    setReady(false); setMeasurement(++version.current);
  }, []);
  const onBounds = useCallback<OnSymbolBounds>((part, _symbol, bounds) =>
  {
    partBounds.current.set(part.id, bounds); requestMeasurement();
  }, [requestMeasurement]);
  const onAnnotationBounds = useCallback<OnAnnotationBounds>(() => requestMeasurement(), [requestMeasurement]);
  const onPictureStatus = useCallback(() => requestMeasurement(), [requestMeasurement]);
  const pictureCount = initial.document.pictures?.length ?? 0;
  useEffect(() =>
  {
    closed.current = false;
    void document.fonts.ready.then(() => { if (!closed.current) { requestMeasurement(); } });
    return () =>
    {
      closed.current = true;
      void queue.current.then(() => bridge.closePrintPreview(initial.session)).catch(() => {});
    };
  }, [initial.session, requestMeasurement]);
  useLayoutEffect(() =>
  {
    const svg = paper.current;
    if (!svg || closed.current || measurement !== version.current) { return; }
    const equationError = svg.querySelector("[data-equation-error]")?.getAttribute("data-equation-error");
    if (equationError)
    {
      setReady(false); setError(equationError); return;
    }
    // Native font probes report completion through PartDrawing's layout callback.
    // A hidden glyph has not supplied its final extent yet.
    if (svg.querySelector('[data-native-text][visibility="hidden"], [data-equation-text][visibility="hidden"]')) { return; }
    const pictureState = pictureProblem(svg, pictureCount);
    if (pictureState === "loading") { return; }
    if (pictureState)
    {
      setReady(false); setError(pictureState.error); return;
    }
    const frames = new Map([...(initial.document.pictures ?? []), ...(initial.document.titleBlocks ?? [])].map((frame) => [frame.id, frame]));
    const measured: PrintMeasurement[] = [];
    for (const element of svg.querySelectorAll<SVGGElement>("[data-print-item]"))
    {
      const id = Number(element.getAttribute("data-print-item"));
      const box = element.getBBox();
      const picture = frames.get(id);
      const part = partBounds.current.get(id);
      // Source extents in sheet units. A picture frame is projected exactly,
      // with its fractional anchor and border, whatever the decoded image covers.
      const source = picture
        ? { left: picture.x * GRID, top: picture.y * GRID, right: (picture.x + picture.width) * GRID, bottom: (picture.y + picture.height) * GRID }
        : part && { left: part.left * GRID, top: part.top * GRID, right: part.right * GRID, bottom: part.bottom * GRID };
      const drawn = picture && !box.width && !box.height ? undefined : box;
      const pad = Number(element.getAttribute("data-print-pad") ?? 1);
      measured.push({ id, bounds: {
        left: Math.min(drawn?.x ?? Infinity, source?.left ?? box.x) - pad,
        top: Math.min(drawn?.y ?? Infinity, source?.top ?? box.y) - pad,
        right: Math.max(drawn ? drawn.x + drawn.width : -Infinity, source?.right ?? box.x + box.width) + pad,
        bottom: Math.max(drawn ? drawn.y + drawn.height : -Infinity, source?.bottom ?? box.y + box.height) + pad,
      } });
    }
    // Print layout expects one extent per wire and component. Include its attached labels.
    const boundsById = new Map(measured.map(item => [item.id, item.bounds]));
    for (const element of svg.querySelectorAll<SVGGElement>("[data-label-owner]"))
    {
      const bounds = boundsById.get(Number(element.getAttribute("data-label-owner")));
      if (!bounds) { continue; }
      const box = element.getBBox();
      bounds.left = Math.min(bounds.left, box.x - 2);
      bounds.top = Math.min(bounds.top, box.y - 2);
      bounds.right = Math.max(bounds.right, box.x + box.width + 2);
      bounds.bottom = Math.max(bounds.bottom, box.y + box.height + 2);
    }
    setError("");
    queue.current = queue.current.then(async () =>
    {
      if (closed.current || measurement !== version.current) { return; }
      const next = await bridge.layoutPrintPreview(initial.session, measured);
      if (!closed.current && measurement === version.current) { setLayout(next); setReady(true); }
    }).catch((reason) => { if (!closed.current && measurement === version.current) { setError(String(reason)); } });
  }, [initial.session, initial.document.pictures, initial.document.titleBlocks, pictureCount, measurement]);
  async function print()
  {
    if (!ready || !layout || running.current) { return; }
    const measuredVersion = version.current;
    running.current = true; setBusy(true); setError(""); setStatus("");
    try
    {
      await bridge.validatePrintPreview(initial.session, layout.revision);
      const equationError = paper.current?.querySelector("[data-equation-error]")?.getAttribute("data-equation-error");
      if (equationError) { throw new Error(equationError); }
      const pictureState = paper.current ? pictureProblem(paper.current, pictureCount) : "loading";
      if (pictureState) { throw new Error(pictureState === "loading" ? "Schematic pictures are still loading. Wait for the current preview." : pictureState.error); }
      if (closed.current || measuredVersion !== version.current) { throw new Error("The print layout changed. Wait for the current preview."); }
      printRequested.current = true;
      window.print(); setStatus("Print dialog requested.");
    }
    catch (reason) { printRequested.current = false; setAutomaticFinished(false); setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }
  useEffect(() =>
  {
    const finished = () =>
    {
      if (automatic && printRequested.current) { printRequested.current = false; setAutomaticFinished(true); }
    };
    window.addEventListener("afterprint", finished);
    return () => window.removeEventListener("afterprint", finished);
  }, [automatic]);
  useEffect(() =>
  {
    if (automatic && ready && layout && !automaticStarted.current)
    {
      automaticStarted.current = true;
      void print();
    }
  }, [automatic, ready, layout]);
  useEffect(() =>
  {
    if (automatic && automaticFinished && !busy && !closed.current)
    {
      setAutomaticFinished(false);
      void close();
    }
  }, [automatic, automaticFinished, busy]);
  async function close()
  {
    if (running.current) { return; }
    running.current = true; closed.current = true; setBusy(true);
    await queue.current;
    try { await bridge.closePrintPreview(initial.session); onClose(); }
    catch (reason) { closed.current = false; setError(String(reason)); }
    finally { running.current = false; setBusy(false); }
  }
  const { document: snapshot, page } = initial;
  const symbols = new Map(snapshot.symbols.map((symbol) => [symbol.id, symbol]));
  const printStyle = { "--print-page-width": `${page.widthUnits}pt`, "--print-page-height": `${page.heightUnits}pt` } as CSSProperties;
  return <dialog ref={ref} className="workbench-dialog print-preview-dialog" style={printStyle} aria-labelledby={title} aria-modal="true" tabIndex={-1}
    onCancel={(event) => { event.preventDefault(); event.stopPropagation(); void close(); }}
    onKeyDown={(event) =>
    {
      event.stopPropagation(); trapFocus(event, ref.current!);
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p") { event.preventDefault(); void print(); }
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s"].includes(event.key.toLowerCase()))) { event.preventDefault(); }
    }}>
    <style media="print">{`@page { size: ${page.widthMm}mm ${page.heightMm}mm; margin: 0; }`}</style>
    <header><h2 id={title}>Print Preview</h2><button type="button" aria-label="Close Print Preview" disabled={busy} onClick={() => void close()}>×</button></header>
    <p className="print-preview-caption">{snapshot.name} · {page.setup.paper} {page.setup.orientation.toLowerCase()}</p>
    <div className="print-preview-paper">
      <svg ref={paper} xmlns="http://www.w3.org/2000/svg" width={`${page.widthUnits}pt`} height={`${page.heightUnits}pt`}
        viewBox={`0 0 ${page.widthUnits} ${page.heightUnits}`} role="img" aria-label={`Print page for ${snapshot.name}`}>
        <rect width="100%" height="100%" fill="white" />
        <g data-print-sheet transform={layout ? `translate(${layout.left} ${layout.top}) scale(${layout.scale})` : undefined}>
          {snapshot.pictures?.map((picture) => <g key={`${snapshot.interactiveOwner}:${picture.id}`} data-print-item={picture.id} data-print-pad={0}>
            <SchematicPicture picture={picture} owner={snapshot.interactiveOwner} print onStatus={onPictureStatus} />
          </g>)}
          {snapshot.titleBlocks?.map((block) => <g key={block.id} data-print-item={block.id} data-print-pad={0}>
            <TitleBlockDrawing block={block} print />
          </g>)}
          {snapshot.wires.map((wire) => <g key={wire.id} data-print-item={wire.id} data-print-pad={wire.kind === "Bus" ? 2 : 1}>
            <line x1={wire.from.x * GRID} y1={wire.from.y * GRID} x2={wire.to.x * GRID} y2={wire.to.y * GRID} stroke="black" strokeWidth={wire.kind === "Bus" ? 4 : 0.8} />
          </g>)}
          {snapshot.parts.map((part) =>
          {
            const symbol = symbols.get(part.id);
            const owned = snapshot.format !== "tsc" && symbol?.class == null && !part.registry && !part.catalogue && draftLayoutMatches(part);
            const notice = symbol?.notices.join(" ") || (!symbol?.available && !owned ? `${part.label}: symbol unavailable (${part.kind}). Saved pins are shown.` : "");
            return <g key={part.id} data-print-item={part.id}>
              <PartDrawing part={part} symbol={symbol} native={snapshot.format === "tsc"} selected={false} print display={display} onBounds={onBounds} />
              {notice && <text className="print-symbol-notice" x={part.at.x * GRID} y={part.at.y * GRID + Math.max(42, (symbol?.bounds.bottom ?? 0) * GRID + 18)}>{notice}</text>}
            </g>;
          })}
          {[...snapshot.shapes, ...snapshot.notes].map((item) => <g key={item.id} data-print-item={item.id}>
            <AnnotationDrawing item={item} selected={false} onBounds={onAnnotationBounds} onPending={requestMeasurement}
              equation={snapshot.formattedNotes?.find((entry) => entry.id === item.id)?.content} />
          </g>)}
          <VirtualConnections sheet={{ ...snapshot, selected: [] }} />
        </g>
      </svg>
    </div>
    {!ready && !error && <p className="print-preview-caption" role="status">Preparing page and font measurements…</p>}
    {error && <p className="dialog-error" role="alert">{error}</p>}
    {status && <p className="print-preview-caption" role="status">{status}</p>}
    <footer><button type="button" disabled={busy || !ready || !layout} onClick={() => void print()}>Print...</button>
      <span className="toolbar-spacer" /><button type="button" data-print-close disabled={busy} onClick={() => void close()}>Close</button></footer>
  </dialog>;
}
