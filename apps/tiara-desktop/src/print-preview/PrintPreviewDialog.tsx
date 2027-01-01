import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { PrintPreviewSession } from "../wasm.ts";
import type { CSSProperties, ReactNode } from "react";
import { Rsx } from "../instruments/Rsx";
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
import type { PrintLayout, PrintMeasurement, PrintPreviewInfo } from "./types";
import "./print-preview.css";

type PreviewEvent =
  | { action: "close" | "print" | "invalidate" | "validated" | "printed" | "afterPrint" | "closed" }
  | { action: "bounds"; id: number; bounds: Bounds }
  | { action: "measure"; version: number }
  | { action: "layout"; layout: PrintLayout }
  | { action: "failed"; reason: string };

type NativeCommand =
  | { action: "validate"; revision: string }
  | { action: "layout"; measured: PrintMeasurement[] }
  | { action: "print" | "close" | "dismiss" };

type PreviewResponse = {
  version: number; ready: boolean; busy: boolean; automatic: boolean;
  status: string; error: string; transform?: string; command?: NativeCommand;
};

function usePreview(initial: PrintPreviewInfo, automatic: boolean, onClose: () => void)
{
  const { session, document: sheet } = initial;
  const paper = useRef<SVGSVGElement>(null);
  const [controller] = useState(() => new PrintPreviewSession(JSON.stringify({
    grid: GRID, pictures: sheet.pictures ?? [], blocks: sheet.titleBlocks ?? [],
  }), automatic));
  const [view, update] = useState<PreviewResponse>(() => JSON.parse(controller.dispatch('{"action":"invalidate"}')));
  const dismiss = useRef(onClose);
  dismiss.current = onClose;
  const retired = useRef(false);
  const pending = useRef<Promise<void>>(Promise.resolve());
  const released = useRef(false);
  const send = useCallback(function dispatch(event: PreviewEvent): void {
    if (retired.current) return;
    const response: PreviewResponse = JSON.parse(controller.dispatch(JSON.stringify(event), paper.current));
    update(response);
    const command = response.command;
    if (!command) return;
    const fail = (reason: unknown) => dispatch({ action: "failed", reason: String(reason) });
    switch (command.action) {
      case "layout":
        pending.current = bridge.layoutPrintPreview(session, command.measured)
          .then(layout => dispatch({ action: "layout", layout })).catch(fail);
        break;
      case "validate":
        pending.current = bridge.validatePrintPreview(session, command.revision)
          .then(() => dispatch({ action: "validated" })).catch(fail);
        break;
      case "print":
        try { window.print(); dispatch({ action: "printed" }); }
        catch (reason) { fail(reason); }
        break;
      case "close":
        pending.current = bridge.closePrintPreview(session)
          .then(() => { released.current = true; dispatch({ action: "closed" }); }).catch(fail);
        break;
      case "dismiss": dismiss.current(); break;
    }
  }, [controller, session]);

  useLayoutEffect(() => send({ action: "measure", version: view.version }), [send, view.version]);
  useEffect(() => { if (view.automatic) send({ action: "print" }); }, [send, view.automatic]);
  useEffect(() => {
    const finished = () => send({ action: "afterPrint" });
    window.addEventListener("afterprint", finished);
    void document.fonts.ready.then(() => send({ action: "invalidate" }));
    return () => {
      retired.current = true;
      controller.free();
      window.removeEventListener("afterprint", finished);
      void pending.current.then(() => {
        if (!released.current) return bridge.closePrintPreview(session);
      }).catch(() => {});
    };
  }, [controller, session, send]);
  return { paper, view, send };
}

export function PrintPreviewDialog({ initial, automatic = false, onClose, display }: {
  initial: PrintPreviewInfo; display: DisplayOptions; automatic?: boolean; onClose: () => void;
}) {
  const ref = useModal("[data-print-close]");
  const title = useId();
  const { paper, view, send } = usePreview(initial, automatic, onClose);
  const invalidate = useCallback(() => send({ action: "invalidate" }), [send]);
  const mounted = useCallback((element: SVGGElement | null) => { if (element) invalidate(); }, [invalidate]);
  const onBounds = useCallback<OnSymbolBounds>((part, _symbol, bounds) =>
    send({ action: "bounds", id: part.id, bounds }), [send]);
  const { document: sheet, page } = initial;
  const symbols = new Map(sheet.symbols.map(symbol => [symbol.id, symbol]));
  const slots: Record<string, ReactNode> = {
    labels: <g data-print-mounted="" ref={mounted}><VirtualConnections sheet={{ ...sheet, selected: [] }} /></g>,
  };
  const pictures = (sheet.pictures ?? []).map(picture => {
    slots[`picture-${picture.id}`] = <SchematicPicture picture={picture} owner={sheet.interactiveOwner} print onStatus={invalidate} />;
    return picture.id;
  });
  const blocks = (sheet.titleBlocks ?? []).map(block => {
    slots[`block-${block.id}`] = <TitleBlockDrawing block={block} print />;
    return block.id;
  });
  const parts = sheet.parts.map(part => {
    const symbol = symbols.get(part.id);
    const native = sheet.format === "tsc";
    const owned = !native && symbol?.class == null && !part.registry && !part.catalogue && draftLayoutMatches(part);
    slots[`part-${part.id}`] = <PartDrawing part={part} symbol={symbol} native={native} selected={false} print display={display} onBounds={onBounds} />;
    return { id: part.id, label: part.label, kind: part.kind, at: part.at, bottom: symbol?.bounds.bottom,
      notices: symbol?.notices, available: !!symbol?.available || owned };
  });
  const annotations = [...sheet.shapes, ...sheet.notes].map(item => {
    slots[`annotation-${item.id}`] = <AnnotationDrawing item={item} selected={false} onBounds={invalidate} onPending={invalidate}
      equation={sheet.formattedNotes?.find(entry => entry.id === item.id)?.content} />;
    return item.id;
  });
  const printStyle = { "--print-page-width": `${page.widthUnits}pt`, "--print-page-height": `${page.heightUnits}pt` } as CSSProperties;
  return <dialog ref={ref} className="workbench-dialog print-preview-dialog" style={printStyle} aria-labelledby={title} aria-modal="true" tabIndex={-1}
    onCancel={event => { event.preventDefault(); event.stopPropagation(); send({ action: "close" }); }}
    onKeyDown={event => {
      event.stopPropagation(); trapFocus(event, ref.current!);
      const modified = event.ctrlKey || event.metaKey;
      if (modified && event.key.toLowerCase() === "p") { event.preventDefault(); send({ action: "print" }); }
      if (event.key === "F5" || (modified && ["n", "o", "s"].includes(event.key.toLowerCase()))) event.preventDefault();
    }}>
    <style media="print">{`@page { size: ${page.widthMm}mm ${page.heightMm}mm; margin: 0; }`}</style>
    <Rsx<PreviewEvent> view="PrintPreviewHeader" send={send}
      snapshot={{ title, name: sheet.name, paper: page.setup.paper, orientation: page.setup.orientation, busy: view.busy }} />
    <div className="print-preview-paper">
      <svg ref={paper} xmlns="http://www.w3.org/2000/svg" width={`${page.widthUnits}pt`} height={`${page.heightUnits}pt`}
        viewBox={`0 0 ${page.widthUnits} ${page.heightUnits}`} role="img" aria-label={`Print page for ${sheet.name}`}>
        <rect width="100%" height="100%" fill="white" />
        <g data-print-sheet transform={view.transform}>
          <Rsx svg view="PrintSheet" snapshot={{ grid: GRID, pictures, blocks, wires: sheet.wires, parts, annotations }} slots={slots} />
        </g>
      </svg>
    </div>
    <Rsx<PreviewEvent> view="PrintPreviewFooter" send={send}
      snapshot={{ ready: view.ready, busy: view.busy, status: view.status, error: view.error }} />
  </dialog>;
}
