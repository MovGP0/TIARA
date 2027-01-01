import { useId, useLayoutEffect, useRef, useState } from "react";
import { usePanelState } from "../docking/panelState";
import { exportGerberLayer } from "../bridge";
import { GerberSession } from "../wasm.ts";
import { LAYER_OPACITY, ZOOM_STEP } from "./render";
import type { GerberLayer } from "./types";
import "./gerber.css";

export function GerberIcon()
{
  return <svg className="icon" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" strokeLinejoin="round">
    <path d="M3 8l9-4 9 4-9 4z M3 12.5l9 4 9-4 M3 17l9 4 9-4" />
  </svg>;
}

type HostCommand =
  | { type: "StageReadyEvent" | "CloseCommand" | "FocusConfirmationCommand" | "FocusExportCommand" }
  | { type: "StateEvent"; value: string }
  | { type: "EditCommand" | "ExportCommand"; index: number };

interface Props
{
  layers: GerberLayer[];
  jobText?: string;
  session: string;
  active: boolean;
  visible: boolean;
  closeRequest: number;
  exportLayer?: typeof exportGerberLayer;
  onEditSource?: (index: number) => void;
  onBusy: (busy: boolean) => void;
  onClose: () => void;
}

/**
 * Viewer for parsed Gerber layers. Layers are stacked in list order, the first one at the bottom.
 * One layer at a time can be exported: the renderer sends only the native session and the layer index;
 * the native side owns the geometry, the save dialog and the write.
 */
export function GerberViewer({ layers, jobText, session, active, visible: inPane, closeRequest, exportLayer = exportGerberLayer,
  onEditSource, onBusy, onClose }: Props)
{
  const root = useRef<HTMLElement>(null);
  const title = useId();
  const lastClose = useRef(closeRequest);
  const [saved, persist] = usePanelState("gerber.viewer", "");
  const viewer = useRef<GerberSession | undefined>(undefined);
  const [stage, setStage] = useState<HTMLDivElement | null>(null);
  const [exporting, setExporting] = useState(false);
  const [focus, setFocus] = useState<"confirmation" | "export">();
  const confirmation = () => root.current?.querySelector<HTMLElement>(".gerber-export-confirm");

  async function save(index: number) {
    const owner = viewer.current;
    onBusy(true);
    setExporting(true);
    confirmation()?.focus();
    let path: string | null = null;
    let failure: string | undefined;
    try { path = await exportLayer(session, index); }
    catch (reason) { failure = reason instanceof Error ? reason.message : String(reason); }
    finally {
      onBusy(false);
      if (viewer.current === owner) {
        setExporting(false);
        owner?.finish(path, failure);
      }
    }
  }

  function dispatch(command: HostCommand) {
    switch (command.type) {
      case "StageReadyEvent": setStage(root.current?.querySelector<HTMLDivElement>("[data-gerber-stage]") ?? null); break;
      case "StateEvent": persist(command.value); break;
      case "EditCommand": onEditSource?.(command.index); break;
      case "ExportCommand": void save(command.index); break;
      case "CloseCommand": onClose(); break;
      case "FocusConfirmationCommand": setFocus("confirmation"); break;
      case "FocusExportCommand": setFocus("export"); break;
    }
  }

  const handler = useRef(dispatch);
  useLayoutEffect(() => { handler.current = dispatch; });
  useLayoutEffect(() => {
    const element = root.current!;
    const controller = new GerberSession(element, title, saved,
      (json: string) => handler.current(JSON.parse(json)), ZOOM_STEP, LAYER_OPACITY);
    viewer.current = controller;
    return () => {
      controller.free();
      viewer.current = undefined;
      element.replaceChildren();
    };
  }, [session]);
  useLayoutEffect(() => { viewer.current?.layers(layers); }, [layers, session]);
  useLayoutEffect(() => { viewer.current?.configure(!!onEditSource, !!jobText); }, [!!onEditSource, !!jobText, session]);

  useLayoutEffect(() => {
    const canvas = stage?.querySelector("canvas");
    if (!inPane || !stage || !canvas) { return; }
    const measure = () => viewer.current?.resize(canvas, window.devicePixelRatio);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(stage);
    return () => observer.disconnect();
  }, [stage, layers, inPane, session]);

  useLayoutEffect(() => {
    if (!active || !inPane) {
      viewer.current?.deactivate(!inPane);
      return;
    }
    const region = root.current;
    if (region && (document.activeElement === region || !region.contains(document.activeElement))
      && !document.querySelector("dialog[open]")) {
      (confirmation() ?? stage ?? region).focus({ preventScroll: true });
    }
  }, [active, inPane, stage]);

  // A Dioxus commit can follow the native response or the focus request.
  useLayoutEffect(() => {
    if (!focus || !active || !inPane || !root.current) { return; }
    const observer = new MutationObserver(restore);
    function restore() {
      const target = focus === "confirmation" ? confirmation()
        : root.current?.querySelector<HTMLButtonElement>(".gerber-export button:enabled");
      if (!target) { return; }
      observer.disconnect();
      target.focus();
      setFocus(undefined);
    }
    observer.observe(root.current, { subtree: true, childList: true, attributes: true, attributeFilter: ["disabled"] });
    restore();
    return () => observer.disconnect();
  }, [focus, active, inPane]);

  useLayoutEffect(() => {
    if (lastClose.current === closeRequest) { return; }
    lastClose.current = closeRequest;
    if (closeRequest > 0) { viewer.current?.close(); }
  }, [closeRequest]);

  return <section ref={root} tabIndex={-1} className="gerber-viewer" role="region" aria-label="Gerber Viewer"
    aria-busy={exporting || undefined} onKeyDown={event => {
      event.stopPropagation();
      if (active && inPane) { viewer.current?.key(event.nativeEvent); }
    }} />;
}
