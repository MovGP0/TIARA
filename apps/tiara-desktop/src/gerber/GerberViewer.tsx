import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import { usePanelState } from "../docking/panelState";
import type { KeyboardEvent, PointerEvent } from "react";
import { exportGerberLayer } from "../bridge";
import { LAYER_OPACITY, ZOOM_STEP, artworkExtent, compileLayer, fitView, formatMillimetres, layerColor, paintLayer, toArtwork, zoomView } from "./render";
import type { GerberView } from "./render";
import type { GerberLayer, GerberPoint } from "./types";
import "./gerber.css";

/** Pixel-mode wheel distance of one standard mouse wheel notch in Chromium/WebView2. */
const WHEEL_NOTCH_PX = 100;
/** Arrow-key pan distance in CSS pixels. */
const PAN_STEP_PX = 48;

export function GerberIcon()
{
  return <svg className="icon" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" strokeLinejoin="round">
    <path d="M3 8l9-4 9 4-9 4z M3 12.5l9 4 9-4 M3 17l9 4 9-4" />
  </svg>;
}

function layerDetails(layer: GerberLayer)
{
  const parts: string[] = [];
  if (layer.function) { parts.push(layer.function.split(",").join(" · ")); }
  if (layer.kind === "drill")
  {
    const marks = layer.geometry.primitives;
    const holes = marks.reduce((count, mark) => count + Number(mark.kind === "flash"), 0);
    const slots = marks.length - holes;
    parts.push(holes + (holes === 1 ? " hole" : " holes"));
    if (slots) { parts.push(slots + (slots === 1 ? " slot" : " slots")); }
  }
  if (layer.polarity === "negative") { parts.push("Negative film · openings shown"); }
  if (layer.polarity === "positive") { parts.push("Positive film"); }
  return parts.join(" · ");
}

interface StageSize { width: number; height: number; pixelRatio: number }
interface Camera { center: GerberPoint; zoom: number }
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

/** Outcome of the last single-layer export, shown inline above the footer. */
type ExportFeedback = { kind: "saved" | "cancelled" | "error"; text: string };

function exportOptionLabel(layer: GerberLayer)
{
  return layer.kind === "drill" ? layer.name + " (drill)" : layer.name;
}

function reasonText(reason: unknown)
{
  return reason instanceof Error ? reason.message : String(reason);
}

/**
 * Viewer for parsed Gerber layers. Layers are stacked in list order, the first one at the bottom.
 * One layer at a time can be exported: the renderer sends only the native session and the layer index;
 * the native side owns the geometry, the save dialog and the write.
 */
export function GerberViewer({ layers, jobText, session, active, visible: inPane, closeRequest, exportLayer = exportGerberLayer,
  onEditSource, onBusy, onClose }: Props)
{
  const ref = useRef<HTMLElement>(null);
  const lastClose = useRef(closeRequest);
  const title = useId();
  const [exportChoice, setExportChoice] = usePanelState("gerber.exportChoice", "");
  const [confirming, setConfirming] = usePanelState<number | null>("gerber.confirming", null);
  const [exporting, setExporting] = useState(false);
  const [feedback, setFeedback] = usePanelState<ExportFeedback | null>("gerber.feedback", null);
  // The ref closes the gap between a click and the re-render that disables the controls.
  const exportBusy = useRef(false);
  const restoreExportFocus = useRef(false);
  const exportButton = useRef<HTMLButtonElement>(null);
  const confirmPanel = useRef<HTMLElement>(null);
  const chosen = exportChoice === "" ? null : Number(exportChoice);
  const stage = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const details = useMemo(() => layers.map(layerDetails), [layers]);
  // Updates replace a single layer. Reuse the other layers' paths and bitmaps
  // even when editing a file in a large fabrication set.
  const [compiled] = useState(() => new WeakMap<GerberLayer, ReturnType<typeof compileLayer>>());
  const operations = useMemo(() => layers.map(layer => {
    let paths = compiled.get(layer);
    if (!paths) { paths = compileLayer(layer); compiled.set(layer, paths); }
    return paths;
  }), [compiled, layers]);
  const extent = useMemo(() => artworkExtent(layers), [layers]);
  const [visible, setVisible] = usePanelState("gerber.visible", () => layers.map(() => true));
  const [size, setSize] = useState<StageSize | null>(null);
  const [camera, setCamera] = usePanelState<Camera | null>("gerber.camera", null);
  const [cursor, setCursor] = useState<GerberPoint | null>(null);
  const drag = useRef<{ x: number; y: number } | null>(null);
  const layerCanvases = useRef<{ canvas: HTMLCanvasElement; key: string; artwork: ReturnType<typeof compileLayer> }[]>([]);
  const fit = useMemo(() => size && extent ? fitView(extent, size.width, size.height) : null, [extent, size]);
  // Keep the inspected artwork point centered and the zoom relative to Fit when a pane is split or resized.
  const view = useMemo(() =>
  {
    if (!camera || !size || !fit) { return fit; }
    const scale = fit.scale * camera.zoom;
    return { scale, offsetX: size.width / 2 - camera.center.x * scale, offsetY: size.height / 2 + camera.center.y * scale };
  }, [fit, size, camera]);
  const shown = visible.filter(Boolean).length;

  useLayoutEffect(() =>
  {
    if (!inPane) { return; }
    const element = stage.current!;
    const measure = () => setSize({ width: element.clientWidth, height: element.clientHeight, pixelRatio: window.devicePixelRatio });
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [inPane]);

  useLayoutEffect(() =>
  {
    if (!active || !inPane)
    {
      drag.current = null;
      setCursor(null);
      return;
    }
    if (!ref.current?.contains(document.activeElement) && !document.querySelector("dialog[open]"))
    {
      (confirmPanel.current ?? stage.current)?.focus({ preventScroll: true });
    }
  }, [active, inPane]);

  useEffect(() =>
  {
    const target = canvas.current;
    if (!target || !size) { return; }
    if (!inPane)
    {
      // The session and view survive a tab switch. Release the full-size layer bitmaps until visible again.
      layerCanvases.current = [];
      target.width = 0;
      return;
    }
    const width = Math.round(size.width * size.pixelRatio); const height = Math.round(size.height * size.pixelRatio);
    if (target.width !== width || target.height !== height) { target.width = width; target.height = height; }
    const context = target.getContext("2d")!;
    context.setTransform(1, 0, 0, 1, 0, 0);
    context.clearRect(0, 0, width, height);
    if (!view) { return; }
    const key = `${width}x${height}:${view.scale}:${view.offsetX}:${view.offsetY}`;
    layers.forEach((_layer, index) =>
    {
      if (!visible[index]) { return; }
      let entry = layerCanvases.current[index];
      const artwork = operations[index];
      if (!entry)
      {
        entry = { canvas: window.document.createElement("canvas"), key: "", artwork };
        layerCanvases.current[index] = entry;
      }
      // Editing the source may change paths without changing either the artwork extent or the camera.
      if (entry.key !== key || entry.artwork !== artwork)
      {
        if (entry.canvas.width !== width || entry.canvas.height !== height) { entry.canvas.width = width; entry.canvas.height = height; }
        paintLayer(entry.canvas.getContext("2d")!, artwork, layerColor(index), view, size.pixelRatio);
        entry.artwork = artwork;
        entry.key = key;
      }
      context.globalAlpha = LAYER_OPACITY;
      context.drawImage(entry.canvas, 0, 0);
    });
    context.globalAlpha = 1;
  }, [inPane, layers, operations, size, view, visible]);

  function moveView(next: GerberView)
  {
    if (size && fit)
    {
      setCamera({ center: toArtwork(next, size.width / 2, size.height / 2), zoom: next.scale / fit.scale });
    }
  }

  function zoomAt(factor: number, x: number, y: number)
  {
    if (view && fit) { moveView(zoomView(view, fit.scale, factor, x, y)); }
  }
  function zoomCenter(factor: number)
  {
    if (size) { zoomAt(factor, size.width / 2, size.height / 2); }
  }
  function pan(dx: number, dy: number)
  {
    if (view) { moveView({ ...view, offsetX: view.offsetX + dx, offsetY: view.offsetY + dy }); }
  }

  useEffect(() =>
  {
    if (!inPane) { return; }
    const element = stage.current!;
    const wheel = (event: WheelEvent) =>
    {
      event.preventDefault();
      const steps = event.deltaMode === WheelEvent.DOM_DELTA_PIXEL ? -event.deltaY / WHEEL_NOTCH_PX : -Math.sign(event.deltaY);
      const rect = element.getBoundingClientRect();
      zoomAt(ZOOM_STEP ** steps, event.clientX - rect.left, event.clientY - rect.top);
    };
    element.addEventListener("wheel", wheel, { passive: false });
    return () => element.removeEventListener("wheel", wheel);
  });

  function local(event: PointerEvent<HTMLElement>)
  {
    const rect = event.currentTarget.getBoundingClientRect();
    return { x: event.clientX - rect.left, y: event.clientY - rect.top };
  }
  function pointerDown(event: PointerEvent<HTMLDivElement>)
  {
    if ((event.button !== 0 && event.button !== 1) || !view) { return; }
    event.preventDefault();
    event.currentTarget.focus();
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { x: event.clientX, y: event.clientY };
  }
  function pointerMove(event: PointerEvent<HTMLDivElement>)
  {
    const at = local(event);
    if (drag.current)
    {
      const dx = event.clientX - drag.current.x; const dy = event.clientY - drag.current.y;
      drag.current = { x: event.clientX, y: event.clientY };
      if (view)
      {
        const moved = { ...view, offsetX: view.offsetX + dx, offsetY: view.offsetY + dy };
        moveView(moved); setCursor(toArtwork(moved, at.x, at.y));
        return;
      }
    }
    setCursor(view ? toArtwork(view, at.x, at.y) : null);
  }
  function pointerEnd(event: PointerEvent<HTMLDivElement>)
  {
    if (drag.current && event.currentTarget.hasPointerCapture(event.pointerId)) { event.currentTarget.releasePointerCapture(event.pointerId); }
    drag.current = null;
  }
  function stageKey(event: KeyboardEvent<HTMLDivElement>)
  {
    if (!active || !inPane || event.nativeEvent.isComposing) { return; }
    const actions: Record<string, () => void> = {
      ArrowLeft: () => pan(PAN_STEP_PX, 0), ArrowRight: () => pan(-PAN_STEP_PX, 0),
      ArrowUp: () => pan(0, PAN_STEP_PX), ArrowDown: () => pan(0, -PAN_STEP_PX),
      "+": () => zoomCenter(ZOOM_STEP), "=": () => zoomCenter(ZOOM_STEP), "-": () => zoomCenter(1 / ZOOM_STEP),
      "0": () => setCamera(null),
    };
    const action = actions[event.key];
    if (action && !event.ctrlKey && !event.metaKey && !event.altKey) { event.preventDefault(); action(); }
  }

  useEffect(() =>
  {
    if (active && inPane && confirming !== null) { confirmPanel.current?.focus(); }
  }, [confirming]);
  useEffect(() =>
  {
    if (restoreExportFocus.current && !exporting && confirming === null)
    {
      restoreExportFocus.current = false;
      if (active && inPane) { exportButton.current?.focus(); }
    }
  });

  function cancelConfirmation()
  {
    if (exportBusy.current) { return; }
    setConfirming(null);
    restoreExportFocus.current = true;
  }
  /** Escape and the close buttons: refused while the native save dialog is open; Escape first dismisses the confirmation. */
  function requestClose(fromEscape: boolean)
  {
    if (exportBusy.current) { return; }
    if (fromEscape && confirming !== null) { cancelConfirmation(); return; }
    onClose();
  }
  useLayoutEffect(() =>
  {
    if (closeRequest === lastClose.current) { return; }
    lastClose.current = closeRequest;
    if (closeRequest > 0) { requestClose(false); }
  }, [closeRequest]);
  async function exportConfirmed()
  {
    if (exportBusy.current || confirming === null) { return; }
    const index = confirming; const name = layers[index].name;
    exportBusy.current = true;
    onBusy(true);
    setExporting(true); setFeedback(null);
    confirmPanel.current?.focus();
    try
    {
      const saved = await exportLayer(session, index);
      setFeedback(saved === null
        ? { kind: "cancelled", text: `Export cancelled. No file was written for ${name}.` }
        : { kind: "saved", text: `Exported ${name} as ${saved}.` });
    }
    catch (reason) { setFeedback({ kind: "error", text: `Could not export ${name}: ${reasonText(reason)}` }); }
    finally
    {
      exportBusy.current = false;
      onBusy(false);
      setExporting(false); setConfirming(null);
      restoreExportFocus.current = true;
    }
  }

  const pendingLayer = confirming === null ? null : layers[confirming];
  const extentText = extent ? `${formatMillimetres(extent.max.x - extent.min.x)} × ${formatMillimetres(extent.max.y - extent.min.y)}` : "No artwork";
  return <section ref={ref} className="gerber-viewer" role="region" aria-label="Gerber Viewer" aria-busy={exporting || undefined}
    onKeyDown={(event) =>
    {
      event.stopPropagation();
      if (!active || !inPane || event.nativeEvent.isComposing) { return; }
      if (event.key === "Escape") { event.preventDefault(); if (!event.repeat) { requestClose(true); } }
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "p", "r", "s", "w"].includes(event.key.toLowerCase())))
      {
        event.preventDefault();
      }
    }}>
    <div className="gerber-body">
      <aside className="gerber-layers" aria-label="Gerber layers">
        <div className="gerber-layer-actions">
          <div className="section-label">LAYERS · {shown}/{layers.length}</div>
          <button type="button" disabled={shown === layers.length} onClick={() => setVisible(layers.map(() => true))}>Show all</button>
        </div>
        <ul data-editable={!!onEditSource || undefined}>
          {layers.map((layer, index) => <li key={index} data-hidden={!visible[index] || undefined}>
            <label title={layer.name}>
              <input type="checkbox" checked={visible[index]} aria-describedby={details[index] ? title + "-" + index : undefined} onChange={(event) =>
              {
                const checked = event.currentTarget.checked;
                setVisible((current) => current.map((value, item) => item === index ? checked : value));
              }} />
              <span className="gerber-swatch" data-gerber-swatch style={{ background: layerColor(index) }} aria-hidden="true" />
              <span className="gerber-layer-name">{layer.name}</span>
            </label>
            {onEditSource && <button type="button" className="gerber-edit" aria-label={"Edit source " + layer.name}
              title={"Edit source " + layer.name} disabled={exporting || confirming !== null} onClick={() => onEditSource(index)}>
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor"
                strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <path d="M4 16 16 4a2.83 2.83 0 0 1 4 4L8 20l-5 1z M14 6l4 4" />
              </svg>
            </button>}
            <button type="button" aria-label={"Isolate " + layer.name} disabled={visible[index] && shown === 1}
              onClick={() => setVisible(layers.map((_, item) => item === index))}>Solo</button>
            {details[index] && <small id={title + "-" + index}>{details[index]}</small>}
          </li>)}
        </ul>
        {jobText && onEditSource && <button type="button" className="gerber-job" title="Inspect Gerber job JSON"
          disabled={exporting || confirming !== null} onClick={() => onEditSource(-1)}>
          <span aria-hidden="true">{"{ }"}</span> Job JSON
        </button>}
      </aside>
      <div className="gerber-column">
        <div className="gerber-toolbar" role="toolbar" aria-label="Gerber view">
          <button type="button" aria-label="Zoom out" title="Zoom out (−)" disabled={!view} onClick={() => zoomCenter(1 / ZOOM_STEP)}>−</button>
          <button type="button" aria-label="Zoom in" title="Zoom in (+)" disabled={!view} onClick={() => zoomCenter(ZOOM_STEP)}>+</button>
          <button type="button" aria-label="Fit artwork" title="Fit artwork (0)" disabled={!view} aria-pressed={!!view && !camera} onClick={() => setCamera(null)}>Fit</button>
          <span className="separator" />
          <output aria-label="Zoom">{view && fit ? `${Math.round(view.scale / fit.scale * 100)}%` : "—"}</output>
          <span className="toolbar-spacer" />
          <span className="gerber-hint">Drag to pan · wheel to zoom</span>
          {!onEditSource && <span className="gerber-read-only">READ-ONLY</span>}
        </div>
        <div ref={stage} className="gerber-stage" data-gerber-stage tabIndex={0} aria-label="Gerber artwork view" aria-keyshortcuts="ArrowLeft ArrowRight ArrowUp ArrowDown + - 0"
          onPointerDown={pointerDown} onPointerMove={pointerMove} onPointerUp={pointerEnd} onPointerCancel={pointerEnd}
          onLostPointerCapture={() => { drag.current = null; }}
          onPointerLeave={() => { if (!drag.current) { setCursor(null); } }} onKeyDown={stageKey}>
          <canvas ref={canvas} role="img" aria-label={`Gerber artwork, ${shown} of ${layers.length} layers visible`}
            data-scale={view?.scale} data-offset-x={view?.offsetX} data-offset-y={view?.offsetY} />
          {!extent && <p className="gerber-empty" role="status">The opened Gerber files contain no drawable artwork.</p>}
        </div>
      </div>
    </div>
    {pendingLayer && confirming !== null && <section ref={confirmPanel} className="gerber-export-confirm" tabIndex={-1} aria-labelledby={title + "-export"}
      aria-describedby={title + "-export-notes"} data-drill={pendingLayer.kind === "drill" || undefined}>
      <h3 id={title + "-export"}>Export one layer as Gerber</h3>
      <p className="gerber-export-layer" title={pendingLayer.name}>
        <span className="gerber-swatch" style={{ background: layerColor(confirming) }} aria-hidden="true" />
        <span>{pendingLayer.name}</span>
      </p>
      <ul id={title + "-export-notes"}>
        <li><strong>Geometry only.</strong> Strokes, flashes and regions are written in millimetres.</li>
        <li><strong>Arcs are approximated</strong> by straight segments.</li>
        <li>The file omits metadata, including layer function, film polarity and comments.</li>
        <li>Dark and clear objects retain their plotted order.{pendingLayer.polarity === "negative" && " This negative film shows openings."}</li>
        {pendingLayer.kind === "drill" && <li><strong>Drill marks become artwork.</strong> A drilling machine needs the original drill file.</li>}
      </ul>
      <div className="gerber-export-buttons">
        {exporting && <span role="status">Waiting for the save dialog…</span>}
        <button type="button" disabled={exporting} onClick={cancelConfirmation}>Cancel</button>
        <button type="button" className="primary" disabled={exporting} onClick={() => { void exportConfirmed(); }}>{exporting ? "Exporting…" : "Export…"}</button>
      </div>
    </section>}
    {feedback && confirming === null && <p className="gerber-export-message" aria-label="Export result" data-kind={feedback.kind} role={feedback.kind === "error" ? "alert" : "status"}>{feedback.text}</p>}
    <footer>
      <output aria-label="Cursor position">{cursor ? `X ${formatMillimetres(cursor.x)} · Y ${formatMillimetres(cursor.y)}` : "X — · Y —"}</output>
      <span className="separator" />
      <output aria-label="Artwork extent">{extentText}</output>
      <span className="toolbar-spacer" />
      <div className="gerber-export" role="group" aria-label="Export Gerber layer">
        <select aria-label="Layer to export" value={exportChoice} title={chosen === null ? undefined : layers.at(chosen)?.name}
          disabled={exporting || confirming !== null || layers.length === 0}
          onChange={(event) => { setExportChoice(event.currentTarget.value); setFeedback(null); }}>
          <option value="" disabled>Choose a layer…</option>
          {layers.map((layer, index) => <option key={index} value={String(index)}>{exportOptionLabel(layer)}</option>)}
        </select>
        <button ref={exportButton} type="button" title="Export the chosen layer's geometry to a new Gerber file"
          disabled={chosen === null || exporting || confirming !== null} onClick={() => { if (chosen !== null) { setFeedback(null); setConfirming(chosen); } }}>Export Gerber…</button>
      </div>
      <button type="button" disabled={exporting} title="Close Gerber Viewer (Esc)" onClick={() => requestClose(false)}>Close</button>
    </footer>
  </section>;
}
