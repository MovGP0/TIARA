import { useCallback, useEffect, useId, useImperativeHandle, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useWheelZoom } from "./editor-options/sheetPreferences";
import { useSheetPalette } from "./editor-options/schemeDisplay";
import type { MouseEvent, PointerEvent, Ref } from "react";
import appIcon from "./brand/icon.svg";
import { fitCamera, fitPageWidth, fitWholePage, fitWindow, GRID, snap, worldPoint, zoomAt } from "./geometry";
import type { PageInfo } from "./page-setup/types";
import type { Camera, PartMeasurement } from "./geometry";
import { logicDisplay } from "./pulseLevels";
import type { LogicMarker } from "./DigitalSteps";
import type { OnSymbolBounds } from "./useSymbolBounds";
import { PartDrawing } from "./Symbol";
import { SchematicPicture } from "./SchematicPicture";
import { SelectionPlacementDrawing } from "./SelectionPlacementDrawing";
import { VirtualConnections } from "./virtual-connections/VirtualConnections";
import { pinPoint } from "./virtual-connections/terminals";
import { labelTarget, type LabelTarget } from "./virtual-connections/netLabels";
import { TitleBlockDrawing } from "./title-block/TitleBlock";
import { schematicClipboardImage } from "./schematicClipboardImage";
import { AnnotationDrawing, MarkerSpan } from "./AnnotationDrawing";
import { editableAnnotationText } from "./annotationText";
import { rectangleSelection } from "./rectangleSelection";
import { panToComponent } from "./component-explorer/navigation";
import { ObjectMenu } from "./shared/ObjectMenu";
import type { ObjectMenuPosition } from "./shared/ObjectMenu";
import type { AnnotationMeasurement, OnAnnotationBounds } from "./AnnotationDrawing";
import type { AnalysisMarkerKind, Edit, Kind, Point, SelectionPlacementPreview, SheetPicture, Snapshot, Tool } from "./types";
import { useShapeDraft } from "./useShapeDraft";
import { projectRoute, useSchematicRoute } from "./useSchematicRoute";
import { groupScope } from "./groupScope";
import { GroupFrames, GroupPorts } from "./SchematicGroups";

export interface SchematicHandle
{
  documentId: string;
  zoom: (factor: number) => void;
  normal: () => void;
  fit: () => void;
  pageWidth: (page: PageInfo) => void;
  wholePage: (page: PageInfo) => void;
  reveal: (ids: number[]) => void;
  revealPoint: (at: Point) => void;
  focus: () => void;
  copyArtwork: (ids: number[], wholeSheet?: boolean) => Promise<Uint8Array>;
}
export interface DisplayOptions { grid: boolean; pins: boolean; labels: boolean; values: boolean; units?: boolean; tolerance?: boolean; packageNumbers?: boolean; wireIds?: boolean }
interface ComponentGesture
{
  pointer: number; id: number; from: Point; world: Point; screen: Point; camera: Camera;
  selected: number[]; ids: number[]; moving: boolean; picture: boolean; titleBlock: boolean; label: boolean;
}
type DragEdit = Extract<Edit, { type: "drag" }>;
interface DragPreview { ids: number[]; delta: Point; edit?: DragEdit }
function dragEdit(gesture: ComponentGesture, delta: Point): DragEdit
{
  return { type: "drag", id: gesture.id, from: gesture.from,
    to: { x: gesture.from.x + delta.x, y: gesture.from.y + delta.y }, selected: gesture.selected };
}
interface PictureLinkGesture
{
  owner: string; id: number; destination: string; x: number; y: number;
  phase: "first" | "clicked" | "second" | "waiting";
}
function plainClick(event: MouseEvent)
{
  return event.button === 0 && !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey;
}
interface SelectionGesture
{
  pointer: number; from: Point; screen: Point; camera: Camera; add: boolean; moving: boolean;
}
interface SelectionRectangle { from: Point; to: Point }
interface ZoomWindowGesture
{
  pointer: number | null; from: Point; camera: Camera;
}
interface MarkerGesture
{
  pointer: number; kind: AnalysisMarkerKind; at: Point; camera: Camera;
}
function snapMarkerEndpoint(point: Point): Point
{
  // FUN_01B1CD00 rounds negative half-grid values away from zero as well.
  return { x: Math.sign(point.x) * Math.round(Math.abs(point.x)), y: Math.sign(point.y) * Math.round(Math.abs(point.y)) };
}

export function wireJunctions(wires: Snapshot["wires"]): Point[]
{
  const contacts = new Map<string, { at: Point; neighbors: Set<string> }>();
  const key = ({ x, y }: Point) => `${x}:${y}`;
  for (const { from, to, kind } of wires)
  {
    if (kind === "Bus" || key(from) === key(to)) { continue; }
    for (const [at, other] of [[from, to], [to, from]])
    {
      const joint = contacts.get(key(at)) ?? { at, neighbors: new Set<string>() };
      joint.neighbors.add(key(other));
      contacts.set(key(at), joint);
    }
  }
  return [...contacts.values()].filter((joint) => joint.neighbors.size >= 3).map((joint) => joint.at);
}
interface Props
{
  document: Snapshot;
  logicMarkers?: LogicMarker[];
  meterValues?: ReadonlyMap<number, string>;
  tool: Tool;
  pendingMacro?: import("./types").ModelPreview;
  pendingPicture?: SheetPicture;
  pendingSelection?: SelectionPlacementPreview;
  enabled: boolean;
  onEdit: (edit: Edit) => Promise<void>;
  onCursor: (point: Point) => void;
  onEscape: () => void;
  onExamPart?: (id: number) => void;
  located?: Set<number>;
  locatedPins?: Point[];
  onProbe?: (at: Point, wire?: number, part?: number, note?: number) => void;
  onPinSelect?: (id: number, pin: number) => void;
  onNetLabel?: (target: LabelTarget) => void;
  onPictureProperties?: (id: number) => void;
  onTitleBlockProperties?: (id: number) => void;
  onEditSymbol?: (id: number) => void;
  onEditProgram?: () => void;
  onTextProperties?: (id: number) => void;
  onTextLink?: (id: number, destination: string) => void;
  controller?: Ref<SchematicHandle>;
  display?: DisplayOptions;
  initialCamera?: Camera;
  fitOnResize?: boolean;
  onCameraChange?: (camera: Camera) => void;
  page?: PageInfo | null;
  autoWire?: boolean | null;
}

export function Schematic({ document, logicMarkers, meterValues, tool, pendingMacro, pendingPicture, pendingSelection, enabled, onEdit, onCursor, onEscape, onExamPart, onProbe, located, locatedPins, onPinSelect, onNetLabel, onPictureProperties, onTitleBlockProperties, onEditSymbol, onEditProgram, onTextProperties, onTextLink, controller, display, initialCamera, fitOnResize, onCameraChange, page, autoWire: preference }: Props)
{
  const ref = useRef<SVGSVGElement>(null);
  const gridId = useId().replaceAll(":", "");
  const [size, setSize] = useState({ width: 800, height: 600 });
  const [camera, setCamera] = useState<Camera>(initialCamera ?? { x: 48, y: 48, scale: 1 });
  useEffect(() => { onCameraChange?.(camera); }, [camera, onCameraChange]);
  useEffect(() =>
  {
    if (page)
    {
      setCamera((current) => current.fit === "pageWidth" ? fitPageWidth(page, size.width)
        : current.fit === "wholePage" ? fitWholePage(page, size.width, size.height) : current);
    }
  }, [page, size.width, size.height]);
  const [cursor, setCursor] = useState<Point>({ x: 0, y: 0 });
  const wheelZoom = useWheelZoom();
  const palette = useSheetPalette();
  const wheelAnchor = useRef<Point | null>(null);
  // Keep the placement preview and coordinates under a stationary mouse after scrolling.
  useLayoutEffect(() =>
  {
    if (!wheelAnchor.current) { return; }
    const world = worldPoint(wheelAnchor.current, camera);
    wheelAnchor.current = null;
    const at = tool === "marker:Input" || tool === "marker:Output" ? snapMarkerEndpoint(world) : snap(world);
    setCursor(at);
    onCursor(at);
  }, [camera, tool, onCursor]);
  const [wireStart, setWireStart] = useState<Point | null>(null);
  const shapeDraft = useShapeDraft(document, tool, onEdit);
  const examArmed = tool === "insertFault" || tool === "revertFault";
  const examFaults = useMemo(() => new Map(document.examManager?.faults.map(({ id, value }) => [id, value])), [document.examManager]);
  const [objectMenu, setObjectMenu] = useState<(ObjectMenuPosition & {
    component?: boolean; label?: LabelTarget; id: number; owner: Snapshot["interactiveOwner"];
  }) | null>(null);
  const [labelMiss, setLabelMiss] = useState(false);
  useEffect(() => { setLabelMiss(false); }, [tool]);
  const measurements = useRef(new Map<number, PartMeasurement>());
  const annotations = useRef(new Map<number, AnnotationMeasurement>());
  const onAnnotationBounds = useCallback<OnAnnotationBounds>((id, measurement) => { annotations.current.set(id, measurement); }, []);
  const onBounds = useCallback<OnSymbolBounds>((part, symbol, bounds) =>
  {
    measurements.current.set(part.id, { part, symbol, bounds });
  }, []);
  useEffect(() =>
  {
    const current = new Set(document.parts.map((part) => part.id));
    for (const id of measurements.current.keys()) { if (!current.has(id)) { measurements.current.delete(id); } }
    const annotationIds = new Set([...document.shapes, ...document.notes].map((item) => item.id));
    for (const id of annotations.current.keys()) { if (!annotationIds.has(id)) { annotations.current.delete(id); } }
  }, [document]);
  const editable = enabled && document.access === "edit";
  const scope = useMemo(() => groupScope(document), [document]);
  const grouped = scope.groups.length > 0;
  const memberId = (element: Element) => {
    const object = element.closest("[data-part-id], [data-wire-id], [data-shape-id], [data-note-id], [data-picture-id], [data-title-block-id], [data-net-label-id]");
    if (!object) { return undefined; }
    return Number(Array.from(object.attributes).find(a => /^data-(part|wire|shape|note|picture|title-block|net-label)-id$/.test(a.name))?.value);
  };
  const symbols = new Map(document.symbols.map((symbol) => [symbol.id, symbol]));
  const pan = useRef<{ pointer: number; last: Point } | null>(null);
  const componentDrag = useRef<ComponentGesture | null>(null);
  const pictureLink = useRef<PictureLinkGesture | null>(null);
  const linksEnabled = tool === "select" && document.access === "edit" && !!onTextLink && !!document.interactiveOwner;
  function followPictureLink()
  {
    const link = pictureLink.current;
    pictureLink.current = null;
    if (!link || !linksEnabled || link.owner !== document.interactiveOwner ||
        document.selected.length !== 1 || document.selected[0] !== link.id) { return; }
    const item = document.pictures?.find(item => item.id === link.id);
    if (item?.actionLink === link.destination) { onTextLink?.(item.id, item.actionLink); }
  }
  // The first click can still be selecting the picture when the browser sends dblclick.
  useEffect(() =>
  {
    if (!linksEnabled || pictureLink.current?.owner !== document.interactiveOwner) { pictureLink.current = null; }
    else if (enabled && pictureLink.current?.phase === "waiting") { followPictureLink(); }
  }, [enabled, linksEnabled, document]);
  const selectionDrag = useRef<SelectionGesture | null>(null);
  const zoomWindow = useRef<ZoomWindowGesture | null>(null);
  const markerDrag = useRef<MarkerGesture | null>(null);
  const [markerPreview, setMarkerPreview] = useState<{ at: Point; reference: Point } | null>(null);
  const [zoomRectangle, setZoomRectangle] = useState<SelectionRectangle | null>(null);
  const [selectionRectangle, setSelectionRectangle] = useState<SelectionRectangle | null>(null);
  const [preview, setPreview] = useState<DragPreview | null>(null);
  const wireEdit = useMemo(() => wireStart && (tool === "wire" || tool === "bus") &&
    (cursor.x !== wireStart.x || cursor.y !== wireStart.y)
    ? { type: tool, from: wireStart, to: { x: cursor.x, y: cursor.y } } as const : undefined,
  [wireStart, tool, cursor.x, cursor.y]);
  const { autoWire, route, warning: routeWarning } = useSchematicRoute(document, controller ? preview?.edit ?? wireEdit : undefined, preference);
  const shifted = route?.moved.filter(item => !preview?.ids.includes(item.id)) ?? [];
  function cancelComponentDrag()
  {
    const gesture = componentDrag.current;
    componentDrag.current = null; setPreview(null);
    if (gesture && ref.current?.hasPointerCapture(gesture.pointer)) { ref.current.releasePointerCapture(gesture.pointer); }
  }
  function cancelSelectionDrag()
  {
    const gesture = selectionDrag.current;
    selectionDrag.current = null; setSelectionRectangle(null);
    if (gesture && ref.current?.hasPointerCapture(gesture.pointer)) { ref.current.releasePointerCapture(gesture.pointer); }
  }
  function cancelZoomWindow()
  {
    const gesture = zoomWindow.current;
    zoomWindow.current = null; setZoomRectangle(null);
    if (gesture?.pointer != null && ref.current?.hasPointerCapture(gesture.pointer)) { ref.current.releasePointerCapture(gesture.pointer); }
  }
  function cancelMarkerDrag()
  {
    const gesture = markerDrag.current;
    if (!gesture) { return; }
    markerDrag.current = null; setMarkerPreview(null);
    if (ref.current?.hasPointerCapture(gesture.pointer)) { ref.current.releasePointerCapture(gesture.pointer); }
  }
  function finishZoomWindow(from: Point, to: Point)
  {
    cancelZoomWindow();
    const fitted = fitWindow(from, to, size.width, size.height);
    if (fitted) { setCamera(fitted); }
    onEscape();
  }
  useEffect(() => { cancelComponentDrag(); cancelSelectionDrag(); cancelZoomWindow(); cancelMarkerDrag(); }, [document, tool]);
  useEffect(() =>
  {
    // A pan's effect can run after the next pointer-down. Cancel only a
    // gesture that captured a different camera, not one started in this view.
    const changed = (saved: Camera) => saved.x !== camera.x || saved.y !== camera.y || saved.scale !== camera.scale;
    if (componentDrag.current && changed(componentDrag.current.camera)) { cancelComponentDrag(); }
    if (selectionDrag.current && changed(selectionDrag.current.camera)) { cancelSelectionDrag(); }
    if (zoomWindow.current && changed(zoomWindow.current.camera)) { cancelZoomWindow(); }
    if (markerDrag.current && changed(markerDrag.current.camera)) { cancelMarkerDrag(); }
  }, [camera]);
  useEffect(() => { cancelZoomWindow(); }, [size.width, size.height]);
  useEffect(() =>
  {
    if (!enabled)
    {
      if (componentDrag.current) { cancelComponentDrag(); }
      if (selectionDrag.current) { cancelSelectionDrag(); }
      if (zoomWindow.current) { cancelZoomWindow(); }
      cancelMarkerDrag();
    }
  }, [enabled]);
  useEffect(() =>
  {
    const cancel = () =>
    {
      pictureLink.current = null;
      setWireStart(null);
      if (componentDrag.current) { cancelComponentDrag(); }
      if (selectionDrag.current) { cancelSelectionDrag(); }
      if (zoomWindow.current) { cancelZoomWindow(); }
      cancelMarkerDrag();
    };
    window.addEventListener("blur", cancel);
    return () => window.removeEventListener("blur", cancel);
  }, []);
  const localDrawing = useMemo(() =>
  {
    if (!preview) { return document; }
    const moving = new Set(preview.ids);
    const move = (point: Point): Point => ({ x: point.x + preview.delta.x, y: point.y + preview.delta.y });
    return { ...document, selected: preview.ids,
      groups: document.groups?.map(group => group.members.length && group.members.every(id => moving.has(id))
        ? { ...group, ports: group.ports.map(port => ({ ...port, at: move(port.at) })) } : group),
      virtualLabels: document.virtualLabels?.map(item => item.at && item.id != null &&
        (moving.has(item.id) || moving.has(item.end.id)) ? { ...item, at: move(item.at) } : item),
      parts: document.parts.map((part) => moving.has(part.id) && !part.locked ? { ...part, at: move(part.at) } : part),
      wires: document.wires.map((wire) => moving.has(wire.id) ? { ...wire, from: move(wire.from), to: move(wire.to) } : wire),
      shapes: document.shapes.map((shape) => moving.has(shape.id) ? { ...shape, from: move(shape.from), to: move(shape.to),
        points: shape.points?.map(move) } : shape),
      pictures: document.pictures?.map((picture) => moving.has(picture.id) ? { ...picture, ...move(picture) } : picture),
      titleBlocks: document.titleBlocks?.map((block) => moving.has(block.id) ? { ...block, ...move(block) } : block),
      notes: document.notes.map((note) => moving.has(note.id) ? { ...note, at: move(note.at),
        marker: note.marker && { ...note.marker, reference: move(note.marker.reference) } } : note) };
  }, [document, preview]);
  const drawing = useMemo(() => route ? projectRoute(localDrawing, route, !!preview) : localDrawing, [localDrawing, route, preview]);
  useEffect(() =>
  {
    if (!ref.current) { return; }
    const observer = new ResizeObserver(([entry]) =>
    {
      // An inactive editor tab has no layout. Retain the last usable viewport for reveal and fit.
      const { width, height } = entry.contentRect;
      if (width && height) { setSize({ width, height }); }
    });
    const svg = ref.current;
    observer.observe(svg);
    const wheel = (event: WheelEvent) =>
    {
      event.preventDefault();
      if (pan.current || componentDrag.current || selectionDrag.current || zoomWindow.current || markerDrag.current) { return; }
      const bounds = svg.getBoundingClientRect();
      const anchor = { x: event.clientX - bounds.left, y: event.clientY - bounds.top };
      const pixels = (page: number) => event.deltaMode === WheelEvent.DOM_DELTA_PAGE ? page
        : event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16 : 1;
      if (wheelZoom || event.ctrlKey || event.metaKey)
      {
        if (!event.deltaY) { return; }
        const factor = Math.exp(-event.deltaY * pixels(bounds.height) * 0.0015);
        setCamera(current => zoomAt(current, factor, anchor));
        return;
      }
      const horizontal = event.shiftKey && !event.deltaX;
      const dx = (horizontal ? event.deltaY : event.deltaX) * pixels(bounds.width);
      const dy = horizontal ? 0 : event.deltaY * pixels(bounds.height);
      wheelAnchor.current = anchor;
      setCamera(current => ({ x: current.x - dx, y: current.y - dy, scale: current.scale }));
    };
    svg.addEventListener("wheel", wheel, { passive: false });
    return () => { observer.disconnect(); svg.removeEventListener("wheel", wheel); };
  }, [wheelZoom]);
  useEffect(() => { setWireStart(null); }, [tool, document.interactiveOwner, document.documentId]);
  // Fit embedded read-only sheets once the SVG has its actual dimensions.
  // Answer and hint updates keep the same circuit ID and preserve manual zoom.
  useEffect(() =>
  {
    if (fitOnResize && size.width && size.height)
    { setCamera(fitCamera(document, size.width, size.height, measurements.current, annotations.current)); }
  }, [fitOnResize, document.documentId, size.width, size.height]);
  const screenPoint = (event: { clientX: number; clientY: number }) =>
  {
    const rect = ref.current?.getBoundingClientRect();
    return { x: event.clientX - (rect?.left ?? 0), y: event.clientY - (rect?.top ?? 0) };
  };
  const center = { x: size.width / 2, y: size.height / 2 };
  useImperativeHandle(controller, () => ({
    documentId: document.documentId ?? "preview",
    zoom: (factor) => setCamera((current) => zoomAt(current, factor, center)),
    normal: () => setCamera((current) => zoomAt(current, 1 / current.scale, center)),
    // Imported and synthesized drafts can request Fit before the first ResizeObserver callback.
    fit: () => setCamera(fitCamera(document, ref.current?.clientWidth || size.width,
      ref.current?.clientHeight || size.height, measurements.current, annotations.current)),
    pageWidth: (page) => setCamera(fitPageWidth(page, size.width)),
    wholePage: (page) => setCamera(fitWholePage(page, size.width, size.height)),
    reveal: (ids) =>
    {
      const selected = new Set(ids);
      const scope = { ...document, parts: document.parts.filter((part) => selected.has(part.id)),
        pictures: document.pictures?.filter((picture) => selected.has(picture.id)),
        titleBlocks: document.titleBlocks?.filter((block) => selected.has(block.id)),
        wires: document.wires.filter((wire) => selected.has(wire.id)), shapes: document.shapes.filter((shape) => selected.has(shape.id)),
        notes: document.notes.filter((note) => selected.has(note.id)) };
      setCamera(fitCamera(scope, size.width, size.height, measurements.current, annotations.current));
    },
    focus: () => ref.current?.focus(),
    copyArtwork: (ids, wholeSheet) => ref.current
      ? schematicClipboardImage(ref.current, ids, wholeSheet)
      : Promise.reject(new Error("The schematic drawing is unavailable.")),
    revealPoint: (at) => setCamera((current) => panToComponent(current, at, size.width, size.height, GRID)),
  }));
  function placeClipboard(at: Point)
  {
    const owner = document.interactiveOwner;
    if (!editable || !owner) { return; }
    if (pendingMacro) { void onEdit({ type: "placeMacro", at }); return; }
    if (pendingPicture) { void onEdit({ type: "placePicture", owner, id: pendingPicture.id, at }); }
    else if (pendingSelection) { void onEdit({ type: "placeSelection", owner, id: pendingSelection.id, at }); }
  }
  function pointerDown(event: PointerEvent<SVGSVGElement>)
  {
    const previous = pictureLink.current;
    pictureLink.current = null;
    if (pan.current || componentDrag.current || selectionDrag.current || zoomWindow.current?.pointer != null || markerDrag.current || !event.isPrimary) { return; }
    if (event.button === 0 && (event.target as Element).closest("[data-equation-link]")) { return; }
    if (linksEnabled && document.interactiveOwner && plainClick(event))
    {
      const target = (event.target as Element).closest("[data-picture-id]");
      const item = target && document.pictures?.find(item => item.id === Number(target.getAttribute("data-picture-id")));
      if (item?.actionLink && scope.direct(item.id))
      {
        const second = previous?.phase === "clicked" && previous.owner === document.interactiveOwner &&
          previous.id === item.id && previous.destination === item.actionLink;
        if (enabled || second)
        {
          pictureLink.current = { owner: document.interactiveOwner, id: item.id, destination: item.actionLink,
            x: event.clientX, y: event.clientY, phase: second ? "second" : "first" };
        }
      }
    }
    ref.current?.focus();
    if (event.button === 1 || (event.button === 0 && tool === "pan"))
    {
      cancelZoomWindow();
      event.preventDefault();
      pan.current = { pointer: event.pointerId, last: screenPoint(event) };
      ref.current?.setPointerCapture(event.pointerId);
      return;
    }
    if (event.button !== 0 || !enabled) { return; }
    if (examArmed)
    {
      event.preventDefault();
      const part = (event.target as Element).closest("[data-part-id]");
      if (part && editable) { onExamPart?.(Number(part.getAttribute("data-part-id"))); }
      return;
    }
    if (tool === "zoomWindow")
    {
      event.preventDefault();
      const at = snap(worldPoint(screenPoint(event), camera));
      if (zoomWindow.current) { finishZoomWindow(zoomWindow.current.from, at); }
      else
      {
        zoomWindow.current = { pointer: event.pointerId, from: at, camera: { ...camera } };
        setZoomRectangle({ from: at, to: at });
        ref.current?.setPointerCapture(event.pointerId);
      }
      return;
    }
    const world = worldPoint(screenPoint(event), camera);
    if (grouped && tool !== "voltageProbe")
    {
      const id = memberId(event.target as Element);
      if (id !== undefined && scope.outside(id)) { event.preventDefault(); return; }
      const child = id != null && scope.child.get(id);
      if (child && id != null && tool === "select" && (!document.selected.includes(id) || scope.partial ||
          !document.parts.some(part => part.id === id && !part.locked)))
      {
        event.preventDefault();
        void onEdit({ type: "selectMany", ids: child.members, add: event.shiftKey });
        return;
      }
      if (child && tool !== "select" && tool !== "wire" && tool !== "bus") { event.preventDefault(); return; }
    }
    if (tool === "voltageProbe")
    {
      event.preventDefault();
      const hit = (event.target as Element).closest("[data-wire-id], [data-part-id], [data-note-id]");
      const wire = hit?.getAttribute("data-wire-id");
      const part = hit?.getAttribute("data-part-id");
      const note = hit?.getAttribute("data-note-id");
      onProbe?.(snap(world), wire == null ? undefined : Number(wire), part == null ? undefined : Number(part), note == null ? undefined : Number(note));
      return;
    }
    if (!editable && tool !== "select") { return; }
    if (tool === "netLabel")
    {
      event.preventDefault();
      const target = labelTarget(document, event.target as Element, snap(world));
      setLabelMiss(!target);
      if (target) { onNetLabel?.(target); }
      return;
    }
    if (tool === "marker:Input" || tool === "marker:Output")
    {
      event.preventDefault();
      const at = snapMarkerEndpoint(world);
      markerDrag.current = { pointer: event.pointerId, kind: tool === "marker:Input" ? "Input" : "Output", at, camera: { ...camera } };
      setMarkerPreview({ at, reference: at });
      ref.current?.setPointerCapture(event.pointerId);
      return;
    }
    const at = snap(world);
    if (tool === "hideReconnect")
    {
      event.preventDefault();
      void onEdit({ type: "toggleWireCrossing", at });
      return;
    }
    if (tool === "placeMacro" || tool === "pastePicture" || tool === "pasteSelection")
    {
      event.preventDefault();
      placeClipboard(at);
      return;
    }
    if (tool === "optimizationTarget" || tool === "controlObject")
    {
      const element = (event.target as Element).closest("[data-part-id]");
      const id = Number(element?.getAttribute("data-part-id"));
      const part = document.parts.find((part) => part.id === id && !part.hidden);
      void onEdit({ type: tool, id: part?.id ?? null });
      return;
    }
    if (tool.startsWith("shape:"))
    {
      setCursor(at);
      onCursor(at);
      // Polygon uses the click count to finish on a double-click.
      if (!shapeDraft.polygon) { shapeDraft.click(at); }
      return;
    }
    if (tool === "wire" || tool === "bus")
    {
      if (preference === null) { return; }
      if (wireStart && (wireStart.x !== at.x || wireStart.y !== at.y))
      {
        onEdit({ type: tool, from: wireStart, to: at });
        setWireStart(null);
      }
      else { setWireStart(at); setCursor(at); }
      return;
    }
    if (tool === "note:Text") { onEdit({ type: "note", kind: "Text", at }); return; }
    // Keep the browser's default mouse focus from overriding the inspector
    // if placement finishes before pointer-up.
    if (tool !== "select") { event.preventDefault(); }
    if (tool.startsWith("library:"))
    {
      const [, id, unit, style] = tool.split(":");
      onEdit({ type: "placeLibraryPart", id: Number(id), unit: Number(unit), style: Number(style), at }); return;
    }
    if (tool.startsWith("model:")) { onEdit({ type: "placeModel", id: Number(tool.slice(6)), at }); return; }
    if (tool.startsWith("component:")) { onEdit({ type: "placeComponent", id: tool.slice(10), at }); return; }
    if (tool !== "select")
    {
      onEdit({ type: "place", kind: tool as Kind, at });
      return;
    }
    const element = (event.target as Element).closest("[data-part-id], [data-wire-id], [data-shape-id], [data-note-id], [data-picture-id], [data-title-block-id], [data-net-label-id]");
    const labelId = element?.getAttribute("data-net-label-id");
    const label = labelId ? document.virtualLabels?.find(item => item.id === Number(labelId)) : undefined;
    const pictureId = element?.getAttribute("data-picture-id");
    const titleBlockId = element?.getAttribute("data-title-block-id");
    const shapeId = element?.getAttribute("data-shape-id");
    const id = element?.getAttribute("data-part-id") ?? element?.getAttribute("data-wire-id") ?? shapeId ?? element?.getAttribute("data-note-id") ?? pictureId ?? titleBlockId ?? labelId;
    const shape = shapeId == null || document.format !== "tsm" ? undefined : document.shapes.find(item => item.id === Number(shapeId));
    const part = document.parts.find((part) => part.id === Number(element?.getAttribute("data-part-id")));
    const picture = pictureId == null ? undefined : document.pictures?.find((item) => item.id === Number(pictureId));
    const titleBlock = titleBlockId == null ? undefined : document.titleBlocks?.find((item) => item.id === Number(titleBlockId));
    const framed = picture ?? titleBlock;
    const drag = framed ? { id: framed.id, at: { x: framed.x, y: framed.y } }
      : label?.at && label.id != null ? { id: label.id, at: label.at }
      : shape ? { id: shape.id, at: shape.from } : part && !part.locked ? part : undefined;
    if (drag && editable)
    {
      event.preventDefault();
      const ids = document.selected.includes(drag.id) ? [...document.selected] : [drag.id];
      if (grouped && document.selected.includes(drag.id) && (scope.partial ||
        document.parts.some(item => item.locked && scope.child.has(item.id) && ids.includes(item.id)))) { return; }
      componentDrag.current = { pointer: event.pointerId, id: drag.id, from: drag.at, selected: [...document.selected], ids,
        picture: !!picture, titleBlock: !!titleBlock, label: !!label,
        world: worldPoint(screenPoint(event), camera), screen: screenPoint(event), camera: { ...camera }, moving: false };
      setPreview({ ids, delta: { x: 0, y: 0 } });
      // Keep picture and title block clicks on their hit rectangle until there is an actual drag.
      if (!framed && !label) { ref.current?.setPointerCapture(event.pointerId); }
      return;
    }
    if (id)
    {
      if (event.shiftKey && element?.hasAttribute("data-wire-id"))
      {
        event.preventDefault();
        void onEdit({ type: "selectNet", id: Number(id) });
        return;
      }
      const selectedNote = element?.hasAttribute("data-note-id") && document.selected.length === 1 && document.selected[0] === Number(id);
      if (!selectedNote) { void onEdit({ type: "select", id: Number(id) }); }
      return;
    }
    event.preventDefault();
    const screen = screenPoint(event);
    selectionDrag.current = { pointer: event.pointerId, from: worldPoint(screen, camera), screen, camera: { ...camera }, add: event.shiftKey, moving: false };
    ref.current?.setPointerCapture(event.pointerId);
  }
  function dragDelta(gesture: ComponentGesture, point: Point): Point
  {
    const at = worldPoint(point, gesture.camera);
    return snap({ x: at.x - gesture.world.x, y: at.y - gesture.world.y });
  }
  function pointerMove(event: PointerEvent<SVGSVGElement>)
  {
    const link = pictureLink.current;
    if (link && event.buttons && (event.clientX !== link.x || event.clientY !== link.y)) { pictureLink.current = null; }
    const point = screenPoint(event);
    if (pan.current?.pointer === event.pointerId)
    {
      const previous = pan.current.last;
      setCamera((current) => ({ ...current, fit: undefined, x: current.x + point.x - previous.x, y: current.y + point.y - previous.y }));
      pan.current.last = point;
    }
    const gesture = componentDrag.current;
    if (gesture?.pointer === event.pointerId)
    {
      gesture.moving ||= Math.hypot(point.x - gesture.screen.x, point.y - gesture.screen.y) >= 3;
      if (gesture.moving)
      {
        if ((gesture.picture || gesture.titleBlock || gesture.label) && !ref.current?.hasPointerCapture(event.pointerId)) { ref.current?.setPointerCapture(event.pointerId); }
        const delta = dragDelta(gesture, point);
        setPreview(previous =>
        {
          if (previous?.delta.x === delta.x && previous.delta.y === delta.y) { return previous; }
          const route = !gesture.picture && !gesture.titleBlock && (delta.x !== 0 || delta.y !== 0) &&
            document.parts.some(part => part.id === gesture.id);
          return { ids: gesture.ids, delta, edit: route ? dragEdit(gesture, delta) : undefined };
        });
      }
    }
    const selection = selectionDrag.current;
    if (selection?.pointer === event.pointerId)
    {
      selection.moving ||= Math.hypot(point.x - selection.screen.x, point.y - selection.screen.y) >= 3;
      if (selection.moving) { setSelectionRectangle({ from: selection.from, to: worldPoint(point, selection.camera) }); }
    }
    const world = worldPoint(point, camera);
    const at = tool === "marker:Input" || tool === "marker:Output" ? snapMarkerEndpoint(world) : snap(world);
    const box = zoomWindow.current;
    if (box && event.isPrimary && (box.pointer == null || box.pointer === event.pointerId))
    {
      setZoomRectangle({ from: box.from, to: snap(worldPoint(point, box.camera)) });
    }
    const marker = markerDrag.current;
    if (marker?.pointer === event.pointerId)
    {
      setMarkerPreview({ at: marker.at, reference: snapMarkerEndpoint(worldPoint(point, marker.camera)) });
    }
    setCursor(at);
    onCursor(at);
  }
  function endDrag(event: PointerEvent<SVGSVGElement>, cancel = false)
  {
    const link = pictureLink.current;
    if (link && (cancel || !plainClick(event) || event.clientX !== link.x || event.clientY !== link.y)) { pictureLink.current = null; }
    const marker = markerDrag.current;
    if (marker?.pointer === event.pointerId)
    {
      cancelMarkerDrag();
      if (cancel || !editable) { return; }
      const reference = snapMarkerEndpoint(worldPoint(screenPoint(event), marker.camera));
      if (reference.x !== marker.at.x || reference.y !== marker.at.y)
      {
        void onEdit({ type: "analysisMarker", kind: marker.kind, at: marker.at, reference });
        onEscape();
      }
      return;
    }
    const box = zoomWindow.current;
    if (box?.pointer === event.pointerId)
    {
      if (cancel) { cancelZoomWindow(); }
      else
      {
        const to = snap(worldPoint(screenPoint(event), box.camera));
        if (to.x !== box.from.x || to.y !== box.from.y) { finishZoomWindow(box.from, to); }
        else
        {
          // A click sets the first corner. Keep it after releasing capture so
          // the next click supplies the second corner, as in main.
          box.pointer = null;
          if (ref.current?.hasPointerCapture(event.pointerId)) { ref.current.releasePointerCapture(event.pointerId); }
        }
      }
      return;
    }
    if (pan.current?.pointer === event.pointerId) { pan.current = null; }
    const gesture = componentDrag.current?.pointer === event.pointerId ? componentDrag.current : null;
    const selection = selectionDrag.current?.pointer === event.pointerId ? selectionDrag.current : null;
    if (gesture) { componentDrag.current = null; }
    if (selection) { selectionDrag.current = null; setSelectionRectangle(null); }
    if (ref.current?.hasPointerCapture(event.pointerId)) { ref.current.releasePointerCapture(event.pointerId); }
    if (selection && !cancel)
    {
      const point = screenPoint(event);
      const moved = selection.moving || Math.hypot(point.x - selection.screen.x, point.y - selection.screen.y) >= 3;
      if (moved)
      {
        const ids = rectangleSelection(document, selection.from, worldPoint(point, selection.camera), measurements.current, annotations.current);
        void onEdit({ type: "selectMany", ids: scope.expand(ids), add: selection.add });
      }
      else if (!selection.add) { void onEdit({ type: "select", id: null }); }
    }
    if (!gesture || cancel) { if (gesture) { setPreview(null); } return; }
    const point = screenPoint(event);
    const delta = dragDelta(gesture, point);
    const moved = gesture.moving || Math.hypot(point.x - gesture.screen.x, point.y - gesture.screen.y) >= 3;
    if (moved && document.format === "tsm")
    {
      const drop = event.currentTarget.ownerDocument.elementFromPoint(event.clientX, event.clientY)?.closest("[data-group-drop]");
      if (drop)
      {
        setPreview(null);
        const value = drop.getAttribute("data-group-drop");
        const target = value === "root" ? null : Number(value);
        if (drop.getAttribute("data-sheet-owner") !== document.interactiveOwner || target === (scope.active?.id ?? null)) { return; }
        const ids = document.parts.filter(part => gesture.ids.includes(part.id) && scope.direct(part.id)).map(part => part.id);
        if (ids.length) { void onEdit({ type: "assignGroup", ids, target }); }
        return;
      }
    }
    if (moved && (delta.x !== 0 || delta.y !== 0))
    {
      const action: Edit = gesture.picture
        ? { type: "dragPicture", id: gesture.id, from: [gesture.from.x, gesture.from.y], dx: delta.x, dy: delta.y, selected: gesture.selected }
        : gesture.titleBlock
        ? { type: "dragTitleBlock", id: gesture.id, from: [gesture.from.x, gesture.from.y], dx: delta.x, dy: delta.y, selected: gesture.selected }
        : dragEdit(gesture, delta);
      void onEdit(action).finally(() => setPreview(null));
    }
    else if (scope.child.has(gesture.id) || ((gesture.picture || gesture.titleBlock || gesture.label) && gesture.selected.length === 1 && gesture.selected[0] === gesture.id)) { setPreview(null); }
    else
    {
      if (onPinSelect && document.format === "tsm" && display?.pins !== false && !gesture.picture && !gesture.titleBlock)
      {
        const part = document.parts.find(item => item.id === gesture.id);
        const at = snap(gesture.world);
        const index = part?.pins.findIndex((_, i) =>
        {
          const point = pinPoint(part, i);
          return point.x === at.x && point.y === at.y;
        });
        if (index != null && index >= 0) { onPinSelect(gesture.id, index + 1); }
      }
      void onEdit({ type: "select", id: gesture.id }).finally(() => setPreview(null));
    }
  }
  const meterIds = new Set([...(document.impedanceMeters ?? []), ...(document.quickMeters ?? [])].map(meter => meter.id));
  return <div className="canvas-area" {...palette}>
    <svg ref={ref} className={`schematic tool-${tool}`} role="application" aria-label="Schematic sheet" tabIndex={0}
      data-zoom={camera.scale} data-camera-x={camera.x} data-camera-y={camera.y}
      data-pins-visible={display?.pins ?? true}
      data-dragging={!!preview}
      data-selecting={!!selectionRectangle}
      data-zoom-window={!!zoomRectangle}
      onPointerDown={pointerDown} onPointerMove={pointerMove} onPointerUp={(event) => endDrag(event)}
      onClick={(event) =>
      {
        if (pictureLink.current && event.detail === 1 && plainClick(event)) { pictureLink.current.phase = "clicked"; }
        if (editable && shapeDraft.polygon && event.button === 0 && !(event.target as Element).closest("[data-equation-link]"))
        {
          shapeDraft.click(snap(worldPoint(screenPoint(event), camera)), event.detail === 2);
        }
      }}
      onPointerCancel={(event) => { setWireStart(null); endDrag(event, true); }} onLostPointerCapture={(event) => endDrag(event, true)}
      onPointerLeave={() => { if ((componentDrag.current?.picture || componentDrag.current?.titleBlock || componentDrag.current?.label) && !componentDrag.current.moving) { cancelComponentDrag(); } }}
      onDoubleClick={(event) =>
      {
        if (document.access !== "edit" || tool !== "select" || (event.target as Element).closest("[data-equation-link]")) { return; }
        const target = grouped ? memberId(event.target as Element) : undefined;
        if (target != null && !scope.direct(target)) { return; }
        if (onEditProgram && enabled && plainClick(event))
        {
          // Pointer capture during a component gesture can retarget the click to the sheet.
          const hit = event.currentTarget.ownerDocument.elementFromPoint(event.clientX, event.clientY);
          const part = hit?.closest("[data-part-id]");
          if (part && Number(part.getAttribute("data-part-id")) === document.selected[0]) { onEditProgram(); return; }
        }
        if ((event.target as Element).closest("[data-net-label-id]"))
        {
          const target = labelTarget(document, event.target as Element, snap(worldPoint(screenPoint(event), camera)));
          if (target) { onNetLabel?.(target); }
          return;
        }
        const element = (event.target as Element).closest("[data-picture-id], [data-title-block-id], [data-note-id]");
        const picture = element?.getAttribute("data-picture-id");
        const titleBlock = element?.getAttribute("data-title-block-id");
        const note = element?.getAttribute("data-note-id");
        if (picture)
        {
          const item = document.pictures?.find(item => item.id === Number(picture));
          if (!item?.actionLink) { onPictureProperties?.(Number(picture)); }
          else if (plainClick(event) && pictureLink.current?.phase === "second" && pictureLink.current.id === item.id)
          {
            if (enabled) { followPictureLink(); }
            else { pictureLink.current.phase = "waiting"; }
          }
        }
        if (titleBlock) { onTitleBlockProperties?.(Number(titleBlock)); }
        if (note) { onTextProperties?.(Number(note)); }
      }}
      onContextMenu={(event) =>
      {
        const target = grouped ? memberId(event.target as Element) : undefined;
        if (!componentDrag.current && target != null && !scope.direct(target)) { event.preventDefault(); return; }
        if (wireStart) { event.preventDefault(); setWireStart(null); }
        else if (examArmed || tool === "netLabel" || tool === "placeMacro" || tool === "pastePicture" || tool === "pasteSelection") { event.preventDefault(); onEscape(); }
        else if (markerDrag.current) { event.preventDefault(); cancelMarkerDrag(); onEscape(); }
        else if (componentDrag.current || selectionDrag.current || zoomWindow.current)
        { event.preventDefault(); cancelComponentDrag(); cancelSelectionDrag(); cancelZoomWindow(); }
        else if (editable && tool === "select")
        {
          const label = onNetLabel && labelTarget(document, event.target as Element, snap(worldPoint(screenPoint(event), camera)));
          if (label)
          {
            event.preventDefault();
            setObjectMenu({ source: event.currentTarget, x: event.clientX, y: event.clientY,
              id: label.end.id, label, owner: document.interactiveOwner });
            return;
          }
          const part = (event.target as Element).closest("[data-part-id]");
          const id = Number(part?.getAttribute("data-part-id"));
          if (part && document.selected.length === 1 && document.selected[0] === id)
          {
            event.preventDefault();
            setObjectMenu({ source: event.currentTarget, x: event.clientX, y: event.clientY,
              id, component: true, owner: document.interactiveOwner });
            return;
          }
          if (!onTextProperties) { return; }
          const note = (event.target as Element).closest("[data-note-id]");
          const item = document.notes.find((candidate) => candidate.id === Number(note?.getAttribute("data-note-id")));
          if (item && editableAnnotationText(item, document.format === "tsc") && note?.querySelector("[data-equation-link]"))
          {
            event.preventDefault();
            setObjectMenu({ source: event.currentTarget, x: event.clientX, y: event.clientY,
              id: item.id, owner: document.interactiveOwner });
          }
        }
      }}
      onKeyDown={(event) =>
      {
        pictureLink.current = null;
        if (tool === "zoomWindow")
        {
          if (zoomWindow.current) { event.preventDefault(); event.stopPropagation(); }
          if (event.key === "Escape") { event.preventDefault(); cancelZoomWindow(); onEscape(); }
          return;
        }
        if (markerDrag.current)
        {
          event.preventDefault(); event.stopPropagation();
          if (event.key === "Escape") { cancelMarkerDrag(); onEscape(); }
          return;
        }
        if (componentDrag.current || selectionDrag.current)
        {
          event.preventDefault(); event.stopPropagation();
          if (event.key === "Escape") { cancelComponentDrag(); cancelSelectionDrag(); }
          return;
        }
        if (enabled && tool === "select" && !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey)
        {
          const target = (event.target as Element).closest("[data-part-id]")?.getAttribute("data-part-id");
          const id = target ? Number(target) : event.target === event.currentTarget && document.selected.length === 1
            ? document.selected[0] : undefined;
          if (id !== undefined && meterIds.has(id) && (event.key === "Enter" || (target && event.key === " ")))
          {
            event.preventDefault();
            event.stopPropagation();
            if (!event.repeat) { void onEdit({ type: "select", id }); }
            return;
          }
        }
        if (editable && shapeDraft.polygon && (event.key === "Enter" || event.key === "Backspace"))
        {
          event.preventDefault();
          event.stopPropagation();
          if (event.key === "Backspace") { shapeDraft.undo(); }
          else if (!event.repeat) { shapeDraft.finish(); }
          return;
        }
        if (event.key === "Escape") { setWireStart(null); onEscape(); }
        if (event.key === "Home") { event.preventDefault(); setCamera(fitCamera(document, size.width, size.height, measurements.current, annotations.current)); }
        if (["+", "="].includes(event.key)) { event.preventDefault(); setCamera((current) => zoomAt(current, 1.25, center)); }
        if (event.key === "-") { event.preventDefault(); setCamera((current) => zoomAt(current, 0.8, center)); }
        if (examArmed) { return; }
        const delta = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key];
        if (pendingMacro || pendingPicture || pendingSelection)
        {
          if (event.key === " ") { event.preventDefault(); }
          if (event.key === "Enter") { event.preventDefault(); placeClipboard(cursor); }
          if (delta && editable)
          {
            event.preventDefault();
            const at = { x: cursor.x + delta[0], y: cursor.y + delta[1] };
            setCursor(at); onCursor(at);
          }
          return;
        }
        if (delta && editable)
        {
          event.preventDefault();
          if (scope.partial) { void onEdit({ type: "selectMany", ids: scope.expand(document.selected), add: false }); }
          else { void onEdit({ type: "move", dx: delta[0], dy: delta[1] }); }
        }
      }}>
      <defs>
        <pattern id={gridId} width={GRID * camera.scale} height={GRID * camera.scale} x={camera.x} y={camera.y} patternUnits="userSpaceOnUse">
          <circle cx="0" cy="0" r="0.85" className="grid-dot" />
        </pattern>
      </defs>
      <rect className="grid-fill" width="100%" height="100%" fill={`url(#${gridId})`} visibility={display?.grid === false ? "hidden" : "visible"} />
      <g data-testid="world" transform={`translate(${camera.x} ${camera.y}) scale(${camera.scale})`}>
        {drawing.pictures?.map((picture) => <SchematicPicture key={`${document.interactiveOwner}:${picture.id}`}
          picture={picture} owner={document.interactiveOwner} selected={drawing.selected.includes(picture.id)}
          outsideGroup={scope.outside(picture.id)} linksEnabled={enabled && linksEnabled && !preview && scope.direct(picture.id)} />)}
        {drawing.titleBlocks?.map((block) => <TitleBlockDrawing key={`${document.interactiveOwner}:title-block:${block.id}`}
          block={block} selected={drawing.selected.includes(block.id)} outsideGroup={scope.outside(block.id)} />)}
        {grouped && <GroupFrames sheet={drawing} enabled={enabled && tool === "select"}
          select={(group, add) => void onEdit({ type: "selectMany", ids: group.members, add })} />}
        {drawing.wires.map((wire) => <g key={wire.id} data-wire-id={wire.id} data-outside-group={scope.outside(wire.id) || undefined} className={`wire ${wire.kind === "Bus" ? "bus" : ""} ${(located?.has(wire.id) ?? drawing.selected.includes(wire.id)) ? "selected" : ""}`}>
          <line className="wire-hit" x1={wire.from.x * GRID} y1={wire.from.y * GRID} x2={wire.to.x * GRID} y2={wire.to.y * GRID} />
          <line x1={wire.from.x * GRID} y1={wire.from.y * GRID} x2={wire.to.x * GRID} y2={wire.to.y * GRID} />
        </g>)}
        {wireJunctions(drawing.wires).map(({ x, y }) => <circle key={`${x}:${y}`} className="wire-junction"
          cx={x * GRID} cy={y * GRID} r={2.75} aria-hidden="true" />)}
        {(drawing.netNames ?? []).filter((net) => display?.wireIds || net.visible).map((net) =>
          <text key={net.wire ?? net.name} className="net-name" data-wire-label-for={net.wire} data-outside-group={net.wire != null && scope.outside(net.wire) || undefined}
            x={net.at.x * GRID} y={net.at.y * GRID} dy={net.wire == null ? undefined : -3}>{net.name}</text>)}
        {drawing.parts.map((part) => <PartDrawing key={part.id} part={part} selected={located?.has(part.id) ?? drawing.selected.includes(part.id)}
          examFault={examFaults.get(part.id)}
          outsideGroup={scope.outside(part.id)}
          meter={tool === "select" && scope.direct(part.id) && meterIds.has(part.id)}
          liveValue={meterValues?.get(part.id)} display={display}
          targeted={document.optimizationTarget?.id === part.id}
          controlled={document.controlObject?.id === part.id}
          symbol={symbols.get(part.id)} native={document.format === "tsc"} onBounds={onBounds} />)}
        {[...drawing.notes, ...drawing.shapes].map((item) => <AnnotationDrawing key={item.id} item={item} selected={located?.has(item.id) ?? drawing.selected.includes(item.id)}
          equation={drawing.formattedNotes?.find((entry) => entry.id === item.id)?.content} onBounds={onAnnotationBounds}
          outsideGroup={scope.outside(item.id)} interactive={enabled && tool === "select" && scope.direct(item.id)}
          onLink={enabled && tool === "select" && scope.direct(item.id) && onTextLink ? (destination) => onTextLink(item.id, destination) : undefined} />)}
        {locatedPins?.map(({ x, y }) => <circle key={x + ":" + y} cx={x * GRID} cy={y * GRID} r={5}
          stroke="var(--accent-bright)" strokeWidth={2} fill="none" pointerEvents="none" aria-hidden="true" />)}
        {logicMarkers?.map(({ net, at, name, level }) => <g key={net} pointerEvents="none" role="img"
          aria-label={`${name} ${logicDisplay[level].name}`} transform={`translate(${at.x * GRID} ${at.y * GRID}) scale(${1 / camera.scale})`}>
          <rect x={-7} y={-17} width={14} height={16} rx={2} fill={logicDisplay[level].color} stroke="white" />
          <text y={-5} textAnchor="middle" fill="white" fontSize={11} fontWeight="bold">{logicDisplay[level].symbol}</text>
        </g>)}
        {wireStart && <path className="wire-preview" fill="none"
          style={{ strokeWidth: tool === "bus" ? 4 : undefined, stroke: routeWarning ? "var(--warning)" : undefined }}
          d={route ? route.wires.map(({ from, to }) => `M${from.x * GRID} ${from.y * GRID} L${to.x * GRID} ${to.y * GRID}`).join(" ")
            : `M${wireStart.x * GRID} ${wireStart.y * GRID} ${autoWire ? `L${cursor.x * GRID} ${wireStart.y * GRID} ` : ""}L${cursor.x * GRID} ${cursor.y * GRID}`} />}
        {shapeDraft.preview(cursor)}
        <VirtualConnections sheet={drawing} outside={scope.outside} />
        {grouped && <GroupPorts sheet={drawing} pending={!!preview && !route?.groups} />}
        {markerPreview && <g className="sheet-annotation selected marker-preview" data-marker-preview aria-hidden="true">
          <MarkerSpan {...markerPreview} />
        </g>}
        {pendingMacro && <g aria-hidden="true" className="pending-macro" pointerEvents="none" opacity={0.65}>
          <PartDrawing part={{ ...pendingMacro.part, id: -1, at: cursor }} symbol={pendingMacro.symbol} selected={false} native={false} />
        </g>}
        {pendingPicture && <SchematicPicture key={`paste:${pendingPicture.id}`} pending
          picture={{ ...pendingPicture, x: cursor.x, y: cursor.y }} owner={document.interactiveOwner} />}
        {pendingSelection && <SelectionPlacementDrawing key={pendingSelection.id} selection={pendingSelection} at={cursor} owner={document.interactiveOwner} />}
        {selectionRectangle && <rect data-selection-rectangle className="selection-rectangle"
          x={Math.min(selectionRectangle.from.x, selectionRectangle.to.x) * GRID}
          y={Math.min(selectionRectangle.from.y, selectionRectangle.to.y) * GRID}
          width={Math.abs(selectionRectangle.to.x - selectionRectangle.from.x) * GRID}
          height={Math.abs(selectionRectangle.to.y - selectionRectangle.from.y) * GRID} />}
        {zoomRectangle && <rect data-zoom-rectangle className="selection-rectangle"
          x={Math.min(zoomRectangle.from.x, zoomRectangle.to.x) * GRID}
          y={Math.min(zoomRectangle.from.y, zoomRectangle.to.y) * GRID}
          width={Math.abs(zoomRectangle.to.x - zoomRectangle.from.x) * GRID}
          height={Math.abs(zoomRectangle.to.y - zoomRectangle.from.y) * GRID} />}
      </g>
    </svg>
    {scope.active && <div className="group-scope" aria-label="Active group">
      <button type="button" disabled={!editable} title="Return to the full schematic"
        onClick={() => void onEdit({ type: "focusGroup", id: null })}>All</button>
      <span aria-hidden="true">/</span><strong>{scope.active.name}</strong>
    </div>}
    {objectMenu && objectMenu.owner === document.interactiveOwner && <ObjectMenu position={objectMenu}
      label={objectMenu.label ? "Net label actions" : objectMenu.component ? "Schematic component actions" : "Schematic text actions"}
      onClose={() => setObjectMenu(null)} actions={objectMenu.label
        ? [{ label: objectMenu.label.existing ? "Edit net label…" : "Add net label…",
          run: () => { if (objectMenu.label) { onNetLabel?.(objectMenu.label); } } }]
        : objectMenu.component
        ? [{ label: "Symbol…", disabled: !onEditSymbol, run: () => onEditSymbol?.(objectMenu.id) }]
        : [{ label: "Properties…", run: () => onTextProperties?.(objectMenu.id) }]} />}
    {shapeDraft.error && <div role="alert" className="shape-warning">{shapeDraft.error}</div>}
    {routeWarning && <div role="alert" className="shape-warning">{routeWarning}</div>}
    {shifted.length > 0 && <div role="status" className="shape-warning">
      Auto Wire will move {shifted.map(({ id }) => document.parts.find(part => part.id === id)?.label || "#" + id).join(", ")}. Press Esc to cancel.
    </div>}
    {tool === "netLabel" && labelMiss && <div role="alert" className="shape-warning">Click an unlocked component pin or a single wire. Buses cannot take net labels.</div>}
    {!pendingMacro && !pendingPicture && !pendingSelection && !tool.startsWith("shape:") &&
      document.parts.length + document.wires.length + document.shapes.length + document.notes.length + (document.pictures?.length ?? 0) + (document.titleBlocks?.length ?? 0) === 0 && <div className="canvas-hint">
      <img className="hint-mark" src={appIcon} alt="" /><h2>A clear space for your next circuit</h2>
      <p>Choose a component, then click the grid.<br />Or open the voltage divider from the File menu.</p>
    </div>}
    {!scope.active && <div className="canvas-label">SCHEMATIC <span>1</span></div>}
    <div className="zoom-controls" aria-label="View controls">
      <button title="Zoom out (-)" aria-label="Zoom out" onClick={() => setCamera((current) => zoomAt(current, 0.8, center))}>−</button>
      <button title="Reset zoom" onClick={() => setCamera((current) => zoomAt(current, 1 / current.scale, center))}>{Math.round(camera.scale * 100)}%</button>
      <button title="Zoom in (+)" aria-label="Zoom in" onClick={() => setCamera((current) => zoomAt(current, 1.25, center))}>+</button>
      <span className="separator" />
      <button title="Fit circuit (Home)" onClick={() => setCamera(fitCamera(document, size.width, size.height, measurements.current, annotations.current))}>Fit</button>
    </div>
  </div>;
}
