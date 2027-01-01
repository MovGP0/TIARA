import { useCallback, useEffect, useId, useImperativeHandle, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useWheelZoom } from "./editor-options/sheetPreferences";
import { useSheetPalette } from "./editor-options/schemeDisplay";
import type { MouseEvent, PointerEvent, Ref } from "react";
import { Rsx } from "./instruments/Rsx";
import { SheetGestures, schematic_key, schematic_junctions } from "./wasm.ts";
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
type DragEdit = Extract<Edit, { type: "drag" }>;
interface DragPreview { ids: number[]; delta: Point; edit?: DragEdit }
interface PictureLinkGesture
{
  owner: string; id: number; destination: string; x: number; y: number;
  phase: "first" | "clicked" | "second" | "waiting";
}
function plainClick(event: MouseEvent)
{
  return event.button === 0 && !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey;
}
interface SelectionRectangle { from: Point; to: Point }
type Start = "Pan" | "Window" | { Marker: AnalysisMarkerKind } | { Select: boolean }
  | { Component: { id: number; at: Point; selected: number[]; child: boolean;
    kind: "picture" | "titleBlock" | "label" | "part" | "shape" } };
type GestureEvent = "Cancel" | "Leave" | { Camera: Camera }
  | { Begin: { start: Start; screen: Point; camera: Camera; pointer: number; grid: number } }
  | { Motion: { pointer: number; point: Point; primary: boolean } }
  | { End: { pointer: number; point: Point; cancel: boolean; dropped: boolean } };
type GestureCommand = { type: "Clear" | "Escape" }
  | { type: "Capture" | "Release"; pointer: number }
  | { type: "Pan"; delta: Point }
  | { type: "Marker"; at: Point; reference: Point }
  | { type: "Select" | "Window" | "Fit"; region: SelectionRectangle }
  | { type: "SelectMany"; region: SelectionRectangle; add: boolean }
  | { type: "Preview" } & DragPreview
  | { type: "Assign"; ids: number[] }
  | { type: "Edit"; edit: Edit }
  | { type: "Commit"; edit: Extract<Edit, { type: "select" | "drag" | "dragPicture" | "dragTitleBlock" }>; pin: Point | null };
type KeyCommand = { type: "Escape" | "Cancel" | "CancelTool" | "LeaveWindow" | "Ignore" | "Consume" | "Prevent" |
  "Finish" | "Undo" | "Fit" | "Place" }
  | { type: "Zoom"; factor: number }
  | { type: "Move" | "Cursor"; delta: Point }
  | { type: "Select"; id: number };
type ViewCommand = "ShowAll" | "ZoomOut" | "ZoomIn" | "Reset" | "Fit";

function snapMarkerEndpoint(point: Point): Point
{
  // FUN_01B1CD00 rounds negative half-grid values away from zero as well.
  return { x: Math.sign(point.x) * Math.round(Math.abs(point.x)), y: Math.sign(point.y) * Math.round(Math.abs(point.y)) };
}

export function wireJunctions(wires: Snapshot["wires"]): Point[]
{
  return JSON.parse(schematic_junctions(JSON.stringify(wires)));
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
  const [gestures] = useState(() => new SheetGestures());
  useEffect(() => () => gestures.free(), [gestures]);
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
  function begin(event: PointerEvent<SVGSVGElement>, start: Start) {
    dispatch({ Begin: { start, pointer: event.pointerId, screen: screenPoint(event), camera, grid: GRID } });
  }
  function dispatch(input: GestureEvent, drop?: Element | null) {
    const commands: GestureCommand[] = JSON.parse(gestures.dispatch(JSON.stringify(input)));
    const svg = ref.current;
    for (const command of commands) {
      switch (command.type) {
        case "Capture":
          if (svg && !svg.hasPointerCapture(command.pointer)) { svg.setPointerCapture(command.pointer); }
          break;
        case "Release":
          if (svg?.hasPointerCapture(command.pointer)) { svg.releasePointerCapture(command.pointer); }
          break;
        case "Clear":
          setPreview(null); setSelectionRectangle(null); setZoomRectangle(null); setMarkerPreview(null);
          break;
        case "Escape": onEscape(); break;
        case "Pan":
          setCamera(current => ({ ...current, fit: undefined, x: current.x + command.delta.x, y: current.y + command.delta.y }));
          break;
        case "Window": setZoomRectangle(command.region); break;
        case "Fit": {
          const fitted = fitWindow(command.region.from, command.region.to, size.width, size.height);
          if (fitted) { setCamera(fitted); }
          onEscape();
          break;
        }
        case "Marker": setMarkerPreview({ at: command.at, reference: command.reference }); break;
        case "Select": setSelectionRectangle(command.region); break;
        case "SelectMany": {
          const ids = rectangleSelection(document, command.region.from, command.region.to, measurements.current, annotations.current);
          void onEdit({ type: "selectMany", ids: scope.expand(ids), add: command.add });
          break;
        }
        case "Preview": setPreview(command); break;
        case "Assign": {
          if (!drop || drop.getAttribute("data-sheet-owner") !== document.interactiveOwner) { break; }
          const value = drop.getAttribute("data-group-drop");
          const target = value === "root" ? null : Number(value);
          if (target === (scope.active?.id ?? null)) { break; }
          const ids = document.parts.filter(part => command.ids.includes(part.id) && scope.direct(part.id)).map(part => part.id);
          if (ids.length) { void onEdit({ type: "assignGroup", ids, target }); }
          break;
        }
        case "Edit": void onEdit(command.edit); break;
        case "Commit": {
          const id = command.edit.id;
          const at = command.pin;
          if (at && id != null && onPinSelect && document.format === "tsm" && display?.pins !== false) {
            const part = document.parts.find(item => item.id === id);
            const index = part?.pins.findIndex((_, i) => {
              const point = pinPoint(part, i);
              return point.x === at.x && point.y === at.y;
            });
            if (index != null && index >= 0) { onPinSelect(id, index + 1); }
          }
          void onEdit(command.edit).finally(() => setPreview(null));
          break;
        }
      }
    }
  }
  function cancelGesture() {
    if (gestures.active() && gestures.kind() !== "pan") { dispatch("Cancel"); }
  }
  useEffect(() => { cancelGesture(); setPreview(null); }, [document, tool]);
  useEffect(() => { dispatch({ Camera: camera }); }, [camera]);
  useEffect(() => { if (gestures.kind() === "window") { dispatch("Cancel"); } }, [size.width, size.height]);
  useEffect(() => { if (!enabled) { cancelGesture(); } }, [enabled]);
  useEffect(() => {
    const cancel = () => { pictureLink.current = null; setWireStart(null); cancelGesture(); };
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
      if (gestures.active()) { return; }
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
    if (gestures.capturing() || !event.isPrimary) { return; }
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
      event.preventDefault();
      begin(event, "Pan");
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
      begin(event, "Window");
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
      begin(event, { Marker: tool === "marker:Input" ? "Input" : "Output" });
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
      begin(event, { Component: { id: drag.id, at: drag.at, selected: document.selected,
        child: scope.child.has(drag.id), kind: picture ? "picture" : titleBlock ? "titleBlock" : label ? "label" : shape ? "shape" : "part" } });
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
    begin(event, { Select: event.shiftKey });
  }
  function pointerMove(event: PointerEvent<SVGSVGElement>)
  {
    const link = pictureLink.current;
    if (link && event.buttons && (event.clientX !== link.x || event.clientY !== link.y)) { pictureLink.current = null; }
    const point = screenPoint(event);
    if (gestures.active()) { dispatch({ Motion: { pointer: event.pointerId, point, primary: event.isPrimary } }); }
    const world = worldPoint(point, camera);
    const at = tool === "marker:Input" || tool === "marker:Output" ? snapMarkerEndpoint(world) : snap(world);
    setCursor(at);
    onCursor(at);
  }
  function endDrag(event: PointerEvent<SVGSVGElement>, cancel = false)
  {
    const link = pictureLink.current;
    if (link && (cancel || !plainClick(event) || event.clientX !== link.x || event.clientY !== link.y)) { pictureLink.current = null; }
    if (!gestures.capturing()) { return; }
    const kind = gestures.kind();
    const drop = !cancel && kind === "component" && document.format === "tsm"
      ? event.currentTarget.ownerDocument.elementFromPoint(event.clientX, event.clientY)?.closest("[data-group-drop]") : undefined;
    dispatch({ End: { pointer: event.pointerId, point: screenPoint(event), dropped: !!drop,
      cancel: cancel || (kind === "marker" && !editable) } }, drop);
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
      onPointerLeave={() => { if (gestures.active()) { dispatch("Leave"); } }}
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
        if (gestures.kind() !== "component" && target != null && !scope.direct(target)) { event.preventDefault(); return; }
        if (wireStart) { event.preventDefault(); setWireStart(null); }
        else if (examArmed || tool === "netLabel" || tool === "placeMacro" || tool === "pastePicture" || tool === "pasteSelection") { event.preventDefault(); onEscape(); }
        else if (gestures.kind() === "marker") { event.preventDefault(); dispatch("Cancel"); onEscape(); }
        else if (gestures.active() && gestures.kind() !== "pan") { event.preventDefault(); dispatch("Cancel"); }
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
        const target = (event.target as Element).closest("[data-part-id]")?.getAttribute("data-part-id");
        const id = target ? Number(target) : event.target === event.currentTarget && document.selected.length === 1
          ? document.selected[0] : undefined;
        const meter = enabled && tool === "select" && !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey &&
          id !== undefined && meterIds.has(id) ? id : undefined;
        const command: KeyCommand = JSON.parse(schematic_key(JSON.stringify({
          key: event.key, gesture: gestures.kind(), meter, part: !!target, repeat: event.repeat, editable,
          pending: !!(pendingMacro || pendingPicture || pendingSelection),
          mode: tool === "zoomWindow" ? "window" : examArmed ? "exam" : shapeDraft.polygon ? "polygon" : "general",
        })));
        if (command.type === "Ignore") { return; }
        if (command.type !== "Escape") { event.preventDefault(); }
        switch (command.type) {
          case "Consume": event.stopPropagation(); break;
          case "Cancel": event.stopPropagation(); dispatch("Cancel"); break;
          case "CancelTool": event.stopPropagation(); dispatch("Cancel"); onEscape(); break;
          case "LeaveWindow": onEscape(); break;
          case "Escape": setWireStart(null); onEscape(); break;
          case "Select": event.stopPropagation(); void onEdit({ type: "select", id: command.id }); break;
          case "Finish": event.stopPropagation(); shapeDraft.finish(); break;
          case "Undo": event.stopPropagation(); shapeDraft.undo(); break;
          case "Fit": setCamera(fitCamera(document, size.width, size.height, measurements.current, annotations.current)); break;
          case "Zoom": setCamera(current => zoomAt(current, command.factor, center)); break;
          case "Place": placeClipboard(cursor); break;
          case "Cursor": {
            const at = { x: cursor.x + command.delta.x, y: cursor.y + command.delta.y };
            setCursor(at); onCursor(at);
            break;
          }
          case "Move":
            if (scope.partial) { void onEdit({ type: "selectMany", ids: scope.expand(document.selected), add: false }); }
            else { void onEdit({ type: "move", dx: command.delta.x, dy: command.delta.y }); }
            break;
        }
      }}>
      <Rsx svg view="SchematicGrid" snapshot={{ id: gridId, grid: GRID, camera, visible: display?.grid !== false }} />
      <g data-testid="world" transform={`translate(${camera.x} ${camera.y}) scale(${camera.scale})`}>
        {drawing.pictures?.map((picture) => <SchematicPicture key={`${document.interactiveOwner}:${picture.id}`}
          picture={picture} owner={document.interactiveOwner} selected={drawing.selected.includes(picture.id)}
          outsideGroup={scope.outside(picture.id)} linksEnabled={enabled && linksEnabled && !preview && scope.direct(picture.id)} />)}
        {drawing.titleBlocks?.map((block) => <TitleBlockDrawing key={`${document.interactiveOwner}:title-block:${block.id}`}
          block={block} selected={drawing.selected.includes(block.id)} outsideGroup={scope.outside(block.id)} />)}
        {grouped && <GroupFrames sheet={drawing} enabled={enabled && tool === "select"}
          select={(group, add) => void onEdit({ type: "selectMany", ids: group.members, add })} />}
        <Rsx svg view="SchematicWires" snapshot={{ grid: GRID, wires: drawing.wires, nets: drawing.netNames ?? [],
          show: !!display?.wireIds, selected: located ? [...located] : drawing.selected,
          outside: scope.active ? drawing.wires.filter(wire => scope.outside(wire.id)).map(wire => wire.id) : [] }} />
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
        <Rsx svg view="SchematicGuides" snapshot={{ grid: GRID, scale: camera.scale, pins: locatedPins ?? [],
          markers: logicMarkers?.map(({ at, name, level }) => ({ at, ...logicDisplay[level], name: name + " " + logicDisplay[level].name })) ?? [],
          start: wireStart, cursor, route: wireStart ? route?.wires : undefined, auto: !!autoWire, bus: tool === "bus", warning: !!routeWarning }} />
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
        <Rsx svg view="SchematicMarquee" snapshot={{ grid: GRID, selection: selectionRectangle, zoom: zoomRectangle }} />
      </g>
    </svg>
    {objectMenu && objectMenu.owner === document.interactiveOwner && <ObjectMenu position={objectMenu}
      label={objectMenu.label ? "Net label actions" : objectMenu.component ? "Schematic component actions" : "Schematic text actions"}
      onClose={() => setObjectMenu(null)} actions={objectMenu.label
        ? [{ label: objectMenu.label.existing ? "Edit net label…" : "Add net label…",
          run: () => { if (objectMenu.label) { onNetLabel?.(objectMenu.label); } } }]
        : objectMenu.component
        ? [{ label: "Symbol…", disabled: !onEditSymbol, run: () => onEditSymbol?.(objectMenu.id) }]
        : [{ label: "Properties…", run: () => onTextProperties?.(objectMenu.id) }]} />}
    <Rsx<ViewCommand> view="SchematicControls" snapshot={{
      active: scope.active?.name, editable, scale: camera.scale, warning: routeWarning, shapeError: shapeDraft.error,
      labelMiss: tool === "netLabel" && labelMiss,
      shifted: shifted.map(({ id }) => document.parts.find(part => part.id === id)?.label || "#" + id),
      icon: !pendingMacro && !pendingPicture && !pendingSelection && !tool.startsWith("shape:") &&
        document.parts.length + document.wires.length + document.shapes.length + document.notes.length +
        (document.pictures?.length ?? 0) + (document.titleBlocks?.length ?? 0) === 0 ? appIcon : undefined,
    }} send={command => {
      if (command === "ShowAll") { void onEdit({ type: "focusGroup", id: null }); }
      else if (command === "Fit") { setCamera(fitCamera(document, size.width, size.height, measurements.current, annotations.current)); }
      else { setCamera(current => zoomAt(current, command === "ZoomOut" ? 0.8 : command === "ZoomIn" ? 1.25 : 1 / current.scale, center)); }
    }} />
  </div>;
}
