import { useEffect, useId, useMemo, useRef, useState, useSyncExternalStore } from "react";
import * as bridge from "../bridge";
import { MenuBar } from "../MenuBar";
import { setTheme, useBlackCanvas, useTheme, type Theme } from "../workbenchTheme";
import type { Menu, MenuItem } from "../MenuBar";
import { Rsx } from "../instruments/Rsx";
import { results_menus, results_page, results_shortcut } from "../wasm.ts";
import type { AnalysisRun, AnalysisStatus, DiagramView, ResultPageAction, ResultPageInfo } from "../analysis";
import { FourierSeriesDialog } from "../fourier-series/FourierSeriesDialog";
import type { SeriesSource } from "../fourier-series/types";
import { FrequencySpectrumDialog } from "../fourier-spectrum/FrequencySpectrumDialog";
import { handleHelpKey, trapFocus, useModal } from "../shared/modal";
import { ResultCanvas } from "./ResultCanvas";
import { bindingColor } from "./plotBindings";
import { coordinateGroups, linkedViews, sharedRanges, zoomOutBindings } from "./coordinateGroups";
import { ArchiveTable } from "./ArchiveTable";
import { DigitalResults } from "./DigitalResults";
import { memberNames } from "./digitalBus";
import { digitalAxis, withDigitalAxis } from "./digitalAxis";
import { RunResults, SnrLimits } from "./RunResults";
import { alignCursor, archivePlot, assertPlotCoordinates, curveRow, extent, initialPlot, navigate, plotRange, resetAxis, resetRanges, resultPlots, shiftedPlot, scrollX, stagedAxis, zoomOut } from "./resultPlot";
import type { Cursor, CurveLayout, PlotState, ResultSession, ResultTool } from "./resultPlot";
import { ComplexValues, NyquistReadout, nyquistUnit } from "./NyquistReadout";
import { SmithReadout } from "./SmithReadout";
import { CursorGrid, FrequencySlope } from "./CursorGrid";
import { CursorPosition } from "./CursorPosition";
import { smithRange } from "./SmithGrid";
import { curveStyle, widthChoices, vectorChoices } from "./presentation";
import type { CurvePresentation, DrawingKind, ResultDefaults } from "./presentation";
import { CurvePresentationDialog, DefaultPresentationDialog } from "./PresentationDialogs";
import { AxisDialog } from "./AxisDialog";
import { GridDialog, gridReference } from "./GridDialog";
import { validPoint } from "./axes";
import { amplitudeCaption, amplitudePlot, axisPoints, canChangeAmplitude, curveAxes } from "./amplitude";
import type { AxisKey, AxisPresentation } from "./axes";
import { ResultPageDialog, ResultPageTabs } from "./ResultPages";
import { AboutDialog } from "../about-box/AboutDialog";
import { labelStyle, vectorLabels } from "./phasorGeometry";
import { localEdit } from "./curveDrawing";
import type { DrawingEdit } from "./curveDrawing";
import type { DrawingTool } from "./PhasorDrawings";
import { ResultTextDialog } from "./ResultTextDialog";
import { archiveTextDraft, initialResultText } from "./resultText";
import type { ArchiveTextAction, ResultTextDraft, ResultTextTools } from "./resultText";
import { ObjectMenu as ResultObjectMenu } from "../shared/ObjectMenu";
import type { ObjectMenuPosition } from "../shared/ObjectMenu";
import { useResultClipboard } from "./useResultClipboard";
import { resultPicture } from "./clipboardArtwork";
import { resultText } from "./resultExport";
import { PostProcessorDialog, evaluationLimit } from "./PostProcessorDialog";
import { useResultPrint } from "./useResultPrint";
import "./result-print.css";
import { playbackSelection, useResultPlayback } from "./useResultPlayback";

type ControlsCommand = "TableCommand" | "CurvesCommand" | "PropertiesCommand" | "AutomaticCommand"
  | { BindingCommand: number } | { RowCommand: number } | { LaneCommand: number } | { AxisCommand: AxisKey };
type CurveCommand = "PropertiesCommand" | { BindingCommand: number }
  | { ShowCommand: [number, boolean] } | { SelectCommand: [number, boolean] };
type HeaderCommand = "CloseCommand" | { ThemeCommand: Theme };
type PageResponse = { saveReason: string | null; canSave: boolean; canPrint: boolean; unavailable: boolean; frequencyColumn: number | null };

export function ResultsWindow({ run, pages, onPageAction, onResult, onProjectChange, session, helpAvailable, onHelp, onClose }: { run: AnalysisRun | null; pages: ResultPageInfo[]; onPageAction: (action: ResultPageAction) => Promise<void>; onResult: (status: AnalysisStatus) => void; onProjectChange: () => Promise<void>; session: ResultSession; helpAvailable: boolean; onHelp: () => Promise<void>; onClose: () => void })
{
  const ref = useModal("[data-result-canvas]");
  const titleId = useId();
  const comparisons = useSyncExternalStore(session.subscribe, session.getComparisons);
  const savedStates = useSyncExternalStore(session.subscribe, session.getSnapshot);
  const original = useMemo(() => run ? resultPlots(run) : [], [run]);
  const measured = useMemo(() => original.map((plot, index) =>
  {
    const item = comparisons[index];
    const shown = amplitudePlot(plot, item?.state ?? savedStates[index]);
    return item ? { ...shown, curves: [...shown.curves, ...item.curves] } : shown;
  }), [original, comparisons, savedStates]);
  const plots = useMemo(() => measured.map((plot, index) => shiftedPlot(plot, comparisons[index]?.state ?? savedStates[index])),
    [measured, comparisons, savedStates]);
  const phasor = run?.phasorDiagram;
  const curvesAvailable = plots.length > 0 || !!phasor;
  const [plotIndex, setPlotIndex] = useState(0);
  const [rowIndex, setRowIndex] = useState(0);
  useEffect(() => { setRowIndex(0); }, [plotIndex, run?.id]);
  const states = { ...savedStates };
  for (const [index, item] of Object.entries(comparisons)) { if (item) { states[Number(index)] = item.state; } }
  const comparing = !!comparisons[plotIndex];
  const hasComparisons = Object.keys(comparisons).length > 0;
  const phasorPresentation = useSyncExternalStore(session.subscribe, session.getPhasor);
  const textPages = useSyncExternalStore(session.subscribe, session.getText);
  const [defaults, setDefaults] = useState<ResultDefaults | null>(null);
  const [propertyDialog, setPropertyDialog] = useState<"width" | "vectorStyle" | "curve" | null>(null);
  const [axisKey, setAxisKey] = useState<AxisKey>("x");
  const [laneIndex, setLaneIndex] = useState<number>();
  useEffect(() => { setLaneIndex(undefined); }, [plotIndex, run?.id]);
  const [axisDialog, setAxisDialog] = useState(false);
  const [gridDialog, setGridDialog] = useState(false);
  const [about, setAbout] = useState(false);
  const [pageDialog, setPageDialog] = useState<"rename" | "clear" | null>(null);
  const [pageBusy, setPageBusy] = useState(false);
  const [exportedCsd, setExportedCsd] = useState<string | null>(null);
  useEffect(() =>
  {
    if (!exportedCsd) { return; }
    const timer = window.setTimeout(() => setExportedCsd(null), 6000);
    return () => window.clearTimeout(timer);
  }, [exportedCsd]);
  const [series, setSeries] = useState(false);
  const [processor, setProcessor] = useState<"add" | "evaluate">();
  const [spectrum, setSpectrum] = useState<SeriesSource | null>(null);
  const [spectrumMenu, setSpectrumMenu] = useState<{ left: number; top: number; source: SeriesSource } | null>(null);
  const pageFocus = useRef(false);
  const pageName = pages.find((page) => page.id === run?.id)?.name ?? run?.title ?? "No result pages";
  useEffect(() =>
  {
    let current = true;
    void bridge.readResultDefaults().then((value) => { if (current) { setDefaults(value); } }).catch((reason) => { if (current) { setError(String(reason)); } });
    return () => { current = false; };
  }, []);
  const [tool, setTool] = useState<ResultTool>("select");
  const [pointerId, setPointerId] = useState<number>();
  const [autoLabel, setAutoLabel] = useState(false);
  const [drawing, setDrawing] = useState<DrawingTool>();
  const [drawingRow, setDrawingRow] = useState<number>();
  const [textDefault, setTextDefault] = useState(initialResultText);
  const [textDialog, setTextDialog] = useState<{ draft: ResultTextDraft; id?: number; cursor?: Cursor }>();
  const textOwner = useRef(textDialog);
  textOwner.current = textDialog;
  const [pendingText, setPendingText] = useState<ResultTextTools["pending"]>();
  const [canvasMenu, setCanvasMenu] = useState<ObjectMenuPosition | null>(null);
  const drawingRequest = useRef(0);
  const [list, setList] = useState(true);
  const [cursors, setCursors] = useState(false);
  const [frequencySlope, setFrequencySlope] = useState(true);
  const [mode, setMode] = useState<"Curves" | "Table">(curvesAvailable ? "Curves" : "Table");
  function showView(view: "Curves" | "Table")
  {
    setMode(view); setTool("select"); setAutoLabel(false); stopDrawing(); setPendingText(undefined);
  }
  useEffect(() =>
  {
    setPlotIndex(0); setTool("select"); setAutoLabel(false); stopDrawing(); setMode(curvesAvailable ? "Curves" : "Table"); setPropertyDialog(null); setAxisDialog(false);
    setTextDialog(undefined); setPendingText(undefined); setCanvasMenu(null); setGridDialog(false); setExportedCsd(null);
    return () => { drawingRequest.current++; };
  }, [run?.id ?? run]);
  const [error, setError] = useState("");
  const [, redraw] = useState(0);
  const plot = plots[plotIndex];
  const digital = !!plot?.digital;
  const smith = !!plot?.smith;
  const activeAxis = digital ? "x" : axisKey;
  const traces = plot?.digital ?? plot?.curves ?? [];
  const state = plot ? states[plotIndex] ?? initialPlot(plot, run?.curveWidth ?? 0) : null;
  const diagrams = useMemo(() => coordinateGroups(plots), [plots]);
  const members = diagrams.find(group => group.includes(plotIndex)) ?? [];
  const bindings = members.length > 1 ? members.map(index => ({
    plot: plots[index], index, state: states[index] ?? initialPlot(plots[index], run?.curveWidth ?? 0), annotations: textPages[index],
  })) : [];
  const display = sharedRanges(bindings);
  const overlays = display.filter(item => item.index !== plotIndex);
  const canvasState = display.find(item => item.index === plotIndex)?.state ?? state;
  function activateBinding(index: number, key?: AxisKey)
  {
    if (pageBusy) { return; }
    stopDrawing(); setPlotIndex(index); setLaneIndex(undefined); setTool("select");
    setPendingText(undefined); setCanvasMenu(null);
    if (key) { setAxisKey(key); setAxisDialog(true); }
  }
  const laneAxesAvailable = !!run?.archive && !!run.id && !comparing;
  const lane = laneAxesAvailable && laneIndex != null ? plot?.digital?.[laneIndex] : undefined;
  const laneAxis = lane && state ? digitalAxis(lane, state) : undefined;
  const layout = state?.groups ?? run?.curveGroups;
  const groups = layout && layout.length > 1 ? layout : undefined;
  const canArrange = !hasComparisons && !pageBusy && mode === "Curves" && diagrams.every(group => group.length === 1)
    && plots.some(diagram => !diagram.digital && diagram.curves.length > 1);
  const canCollect = canArrange && plots.some((diagram, index) => ((states[index]?.groups ?? run?.curveGroups ?? diagram.savedRows)?.length ?? 0) > 1);
  const [arranging, setArranging] = useState(false);
  async function arrangeRows(choice: CurveLayout)
  {
    if (!run || !canArrange) { return; }
    stopDrawing();
    try
    {
      const prepared = session.prepareArrangement(run, plots, choice);
      if (prepared.layouts.length)
      {
        if (!run.id) { throw new Error("Missing archive page."); }
        setPageBusy(true); setArranging(true);
        const status = await bridge.stageResultArchiveLayout(run.id, prepared.layouts);
        onResult(status);
      }
      prepared.apply();
      setRowIndex(0); setTool("select"); setPendingText(undefined); setError("");
    }
    catch (reason) { setError(String(reason)); }
    finally { setPageBusy(false); setArranging(false); }
  }
  const row = groups?.[rowIndex];
  const active = state && row ? curveRow(state, row, rowIndex) : state;
  const imported = row ? plot?.savedRows?.[rowIndex] ?? plot : plot;
  const importedAxis = !!(activeAxis === "x" ? imported?.xFormatting : imported?.yFormatting);
  const amplitude = !!run?.archive && !!plot && activeAxis === "y" && !comparing && canChangeAmplitude(plots, plotIndex, row);
  function amplitudeLimits(scale: AxisPresentation["scale"]): [number, number]
  {
    const current = active!;
    const y = { ...current.axes.y, scale, manualScale: false,
      lower: scale === "logarithmic" ? 1 : 0, upper: scale === "logarithmic" ? 10 : 1 };
    const visible = current.visible.size ? current.visible : new Set(row ?? plot.curves.keys());
    const fitted = stagedAxis(plot, { ...current, visible, axes: { ...current.axes, y }, range: null }, "y");
    if (!row && plot.yAxis !== undefined)
    {
      for (const [index, diagram] of plots.entries())
      {
        if (index === plotIndex || diagram.yAxis !== plot.yAxis) { continue; }
        const peer = states[index] ?? initialPlot(diagram, run?.curveWidth);
        if (!peer.visible.size) { continue; }
        const limits = stagedAxis(diagram, { ...peer, axes: { ...peer.axes, y }, range: null }, "y");
        fitted.lower = Math.min(fitted.lower, limits.lower);
        fitted.upper = Math.max(fitted.upper, limits.upper);
      }
    }
    return [fitted.lower, fitted.upper];
  }
  const axes = phasor ? phasorPresentation.showAxes : state?.showAxes ?? true; const grid = state?.showGrid ?? true;
  const reference = run?.archive && run.id && !hasComparisons ? gridReference(bindings) : null;
  useEffect(() =>
  {
    if (pageBusy || pageDialog) { return; }
    if (!run) { ref.current?.querySelector<HTMLButtonElement>('[aria-label="Close Analysis results"]')?.focus(); }
    else if (pageFocus.current) { ref.current?.querySelector<HTMLButtonElement>('.result-page-tabs [aria-selected="true"]')?.focus(); }
    pageFocus.current = false;
  }, [pageBusy, pageDialog, run?.id]);
  const data = plot && active && extent(plot, active.visible, active.axes);
  const range = plot && active && plotRange(plot, overlays.length ? canvasState! : active);
  const graph = mode === "Curves" && (!!data || (!!groups && !!state?.visible.size));
  const playbackOwner = mode === "Curves" && run?.id ? JSON.stringify([run.id, run.sampleRevision, plotIndex]) : undefined;
  const playback = useResultPlayback(playbackOwner, setError);
  const playable = tool !== "pointer" && !comparing && graph && !drawing && !pendingText && !autoLabel && !pageBusy
    ? playbackSelection(run, plotIndex, state, range) : null;
  const annotations = textPages[plotIndex] ?? [];
  const canAnnotate = mode === "Curves" && !!(phasor || digital || range || annotations.length);
  const { canSave, saveReason, canPrint, unavailable, frequencyColumn: column }: PageResponse = JSON.parse(results_page(JSON.stringify({
    id: !!run?.id, engine: run?.engine, domain: run?.domain, archive: !!run?.archive, fourier: !!run?.fourierSeries,
    noise: !!run?.noiseAnalysis, columns: run?.table.columns ?? [], rows: !!run?.table.rows.length,
    labels: Object.fromEntries(Object.entries(textPages).map(([index, labels]) => [index,
      labels?.map(({ needsAnchor, curvePosition, row }) => ({ needsAnchor, curvePosition, row }))])),
    comparisons: hasComparisons, curves: plots.some(diagram => diagram.curves.length > 0),
    traces: !!traces.length, busy: pageBusy, mode, phasor: !!phasor, plot: !!plot, drawing: !!drawing, smith,
  })));
  const printResult = useResultPrint(ref, session, run, pageName, plotIndex, mode, !canPrint, setError);
  const clipboard = useResultClipboard({ dialog: ref, session, run, pageName, plots: measured, states, plotIndex, rowIndex, mode, busy: pageBusy || !!drawing, setError });
  function update(change: Partial<PlotState>)
  {
    if (!plot) { return; }
    const next = { ...(states[plotIndex] ?? initialPlot(plot, run?.curveWidth ?? 0)), ...change };
    if (change.range !== undefined || change.axes)
    {
      try { assertPlotCoordinates(plot, next); }
      catch (reason) { setError(String(reason)); return; }
    }
    session.update(plotIndex, next); setError("");
  }
  async function stageView(change: Partial<DiagramView>)
  {
    if (!state || !run) { return; }
    if (comparing) { update(change); return; }
    const view = { showAxes: state.showAxes, showGrid: state.showGrid, adjust: state.adjust, ...change };
    if (run.archive && run.id) { await bridge.stageResultArchiveView(run.id, view); }
    session.setPageView(original, run.curveWidth ?? 0, view);
  }
  async function changeView(change: Partial<DiagramView>)
  {
    if (pageBusy) { return; }
    if (run?.archive && run.id && !comparing) { setPageBusy(true); }
    try { await stageView(change); setError(""); }
    catch (reason) { setError(String(reason)); }
    finally { setPageBusy(false); }
  }
  async function applyGrid(slot: number, target: number | undefined, visible: boolean)
  {
    if (!run?.id || !reference || pageBusy) { return; }
    setPageBusy(true);
    let updated = false;
    try
    {
      if (target !== undefined && target !== reference[slot].index)
      {
        onResult(await bridge.stageResultArchiveGrid(run.id, target, slot));
        updated = true;
      }
      if (visible !== grid) { await stageView({ showGrid: visible }); }
      setGridDialog(false); setError("");
    }
    catch (reason)
    {
      if (updated) { throw new Error("The reference axes changed, but grid visibility stayed the same. " + String(reason)); }
      throw reason;
    }
    finally { setPageBusy(false); }
  }
  async function showTrace(curve: number, visible: boolean)
  {
    stopDrawing();
    if (!state || pageBusy) { return; }
    try
    {
      if (run?.archive && run.id && !comparing)
      {
        setPageBusy(true);
        await bridge.stageResultArchiveVisibility(run.id, plotIndex, curve, visible);
      }
      session.setVisible(plotIndex, state, curve, visible);
      setError("");
    }
    catch (reason) { setError(String(reason)); }
    finally { setPageBusy(false); }
  }
  function style(index: number) { return state!.styles[index] ?? curveStyle(traces[index].name, state!.birthWidth); }
  const firstSelected = state?.selected.values().next().value;
  const supportsShift = (i: number) => !!plot && !digital && !smith && !run?.noiseAnalysis && run?.domain !== "frequency"
    && plot.curves[i]?.shiftEnabled !== false && !plot.curves[i]?.amplitudePoints;
  const canShift = !!state && [...state.selected].every(supportsShift);
  async function align()
  {
    if (!state?.b || !run || pageBusy || !supportsShift(state.b.curve)) { return; }
    const index = state.b.curve;
    try
    {
      const next = alignCursor(measured[plotIndex], plot, state);
      if (!next) { return; }
      if (!comparing && run.archive && run.id)
      {
        setPageBusy(true);
        await bridge.stageResultArchivePens(run.id, plotIndex, [index],
          { ...style(index), visible: true }, { ...next.styles[index], visible: true });
        if (session.getSnapshot()[plotIndex] !== state) { return; }
      }
      session.update(plotIndex, next); setError("");
    }
    catch (reason) { setError(String(reason)); }
    finally { setPageBusy(false); }
  }
  const fourierSource = !comparing && run?.id && run.domain === "time" && !run.plots && !run.archive && firstSelected !== undefined ? { pageId: run.id, curve: firstSelected } : undefined;
  const showSpectrumMenu = !!spectrumMenu && spectrumMenu.source.pageId === fourierSource?.pageId && spectrumMenu.source.curve === fourierSource.curve;
  function properties() { if (firstSelected !== undefined) { setPropertyDialog("curve"); } }
  function updateView(view: Pick<PlotState, "axes" | "range">)
  {
    if (!state || !active) { return; }
    const { axes, range } = view;
    if (bindings.length)
    {
      try
      {
        const changes = linkedViews(bindings, plotIndex, view);
        for (const change of changes) { session.update(change.index, change.next); }
        setError("");
      }
      catch (reason) { setError(String(reason)); }
      return;
    }
    if (!row) { update({ axes, range }); return; }
    try { assertPlotCoordinates(plot, { ...active, axes, range }); }
    catch (reason) { setError(String(reason)); return; }
    update({ rows: { ...state.rows, [rowIndex]: { axes, range } } });
  }
  function zoom(next: PlotState["range"])
  {
    if (active) { updateView({ axes: active.axes, range: next && smith ? smithRange(next) : next }); }
  }
  function normal()
  {
    stopDrawing();
    if (!active) { return; }
    if (bindings.length)
    {
      for (const binding of bindings) { session.update(binding.index, resetRanges(binding.state)); }
    }
    else { updateView(resetRanges(active)); }
    setTool("select");
  }
  async function pageAction(action: ResultPageAction)
  {
    await onPageAction(action); setPageDialog(null);
  }
  function activatePage(id: string)
  {
    if (pageBusy) { return; }
    pageFocus.current = true;
    setPageBusy(true); setError("");
    void pageAction({ type: "activate", id }).catch((reason) => setError(String(reason))).finally(() => setPageBusy(false));
  }
  function openArchive()
  {
    if (pageBusy || pageDialog) { return; }
    setPageBusy(true); setError("");
    void bridge.openResultArchive().then((status) =>
    {
      if (status) { pageFocus.current = true; onResult(status); }
    }).catch((reason) => setError(String(reason))).finally(() => setPageBusy(false));
  }
  function saveArchive(saveAs: boolean)
  {
    if (saveReason) { setError(saveReason); return; }
    if (!canSave || !run?.id || pageBusy || pageDialog) { return; }
    const presentation = run.archive ? undefined : measured.map((diagram, index) => ({
      ...archivePlot(diagram, states[index] ?? initialPlot(diagram, run.curveWidth ?? 0), run.curveGroups),
      text: textPages[index]?.map(label => ({
        draft: archiveTextDraft(label), position: label.position, row: label.row ?? 0,
        anchor: label.curvePosition ? label.anchor : undefined, pointTo: label.pointTo,
      })),
    }));
    setPageBusy(true); setError("");
    void bridge.saveResultArchive(run.id, saveAs, presentation, run.sampleRevision).then((status) =>
    {
      if (status) { onResult(status); }
    }).catch((reason) => setError(String(reason))).finally(() => setPageBusy(false));
  }
  async function exportResult(picture: boolean)
  {
    const dialog = ref.current;
    if (!dialog || !run?.id || pageBusy || pageDialog || comparing) { return; }
    setPageBusy(true); setError("");
    try
    {
      const tableIndex = dialog.querySelector<HTMLSelectElement>(".results-window-content .run-results select")?.selectedIndex ?? 0;
      const output = picture ? { target: "picture" as const, image: await resultPicture(dialog) }
        : resultText(run, session, measured[plotIndex], state, mode === "Table", tableIndex);
      if (dialog.open) { await bridge.exportResult(run.id, pageName, run.sampleRevision, plotIndex, output); }
    }
    catch (reason) { setError(String(reason)); }
    finally { setPageBusy(false); }
  }
  async function exportCsd()
  {
    if (!run?.id || !state || pageBusy || pageDialog || comparing) { return; }
    setPageBusy(true); setError(""); setExportedCsd(null);
    try
    {
      // The native writer reads each source column in diagram order. An
      // empty selection means the entire plot, including hidden channels.
      const selected = [...state.selected].sort((a, b) => a - b);
      setExportedCsd(await bridge.exportResultCsd(run.id, pageName, run.sampleRevision, plotIndex, selected));
    }
    catch (reason) { setError(String(reason)); }
    finally { setPageBusy(false); }
  }
  function exportWav()
  {
    if (!run?.id || !plot || pageBusy || pageDialog) { return; }
    // Audio commands number the visible curves starting at one.
    const selection = mode === "Curves" && state?.selected.size
      ? Array.from(state.selected, (curve) => curve + 1) : undefined;
    setPageBusy(true); setError("");
    void bridge.exportResultWav(run.id, selection, run.sampleRevision, run.archive ? plotIndex : undefined)
      .catch((reason) => setError(String(reason))).finally(() => setPageBusy(false));
  }
  async function acceptAxis(presentation: AxisPresentation)
  {
    const accepted = await bridge.validateAxisPresentation(presentation);
    if (lane && laneAxis)
    {
      const id = lane.yAxis;
      if (!run?.id || !state || id == null || lane.sharedAxis) { throw new Error("The selected lane is read-only."); }
      // The next staged edit compares its previous presentation with the native lowercase RGB.
      if (accepted.axisFont.color) { accepted.axisFont.color = accepted.axisFont.color.toLowerCase(); }
      if (accepted.numberFont.color) { accepted.numberFont.color = accepted.numberFont.color.toLowerCase(); }
      await bridge.stageResultArchiveAxis(run.id, plotIndex, { lane: id }, laneAxis, accepted);
      for (const [index, diagram] of plots.entries())
      {
        if (!diagram.digital?.some(item => item.yAxis === id)) { continue; }
        const current = states[index] ?? initialPlot(diagram, run.curveWidth);
        session.update(index, withDigitalAxis(diagram.digital, current, id, accepted));
      }
      stopDrawing(); setError(""); setAxisDialog(false); setTool("select");
      return;
    }
    const current = active!;
    const previous = current.axes[activeAxis];
    const shown = stagedAxis(plot, overlays.length ? canvasState! : current, activeAxis);
    const keepsRange = importedAxis && accepted.lower === shown.lower && accepted.upper === shown.upper
      && accepted.scale === shown.scale && accepted.manualScale === shown.manualScale;
    const { lower, upper } = previous;
    const axis = keepsRange ? { ...accepted, lower, upper } : accepted;
    const nativeAxis = comparing || row ? undefined : activeAxis === "x" ? plot.xAxis : plot.yAxis;
    const changes = Object.fromEntries(Object.entries(axis).filter(([field, value]) => JSON.stringify(previous[field as keyof AxisPresentation]) !== JSON.stringify(value)));
    const updated = plots.flatMap((diagram, index) =>
    {
      const key = index === plotIndex ? activeAxis : nativeAxis === undefined ? undefined
        : diagram.xAxis === nativeAxis ? "x" : diagram.yAxis === nativeAxis ? "y" : undefined;
      if (!key) { return []; }
      const entry = index === plotIndex ? current : states[index] ?? initialPlot(diagram, run?.curveWidth ?? 0);
      const next = { ...entry, axes: { ...entry.axes, [key]: { ...entry.axes[key], ...changes } }, range: keepsRange ? entry.range : null };
      assertPlotCoordinates(diagram, next);
      // Changing scale can make a cursor's sample undefined.
      for (const cursor of ["a", "b"] as const)
      {
        const position = next[cursor];
        if (!position) { continue; }
        const trace = diagram.curves[position.curve];
        if (!trace || !validPoint(axisPoints(trace, next.axes.y.scale)[position.sample] ?? null, next.axes)) { next[cursor] = null; }
      }
      return [{ index, next }];
    });
    if (!comparing && run?.archive && run.id)
    {
      const target = !row ? activeAxis : activeAxis === "x" ? { rowX: rowIndex } : { rowY: rowIndex };
      await bridge.stageResultArchiveAxis(run.id, plotIndex, target, previous, axis);
    }
    for (const { index, next } of updated)
    {
      if (row && index === plotIndex && state)
      {
        session.update(index, { ...state, rows: { ...state.rows, [rowIndex]: { axes: next.axes, range: next.range } },
          a: current.a ? next.a : state.a, b: current.b ? next.b : state.b });
      }
      else { session.update(index, next); }
    }
    stopDrawing(); setError(""); setAxisDialog(false); setTool("select");
  }
  async function acceptPresentation(presentation: CurvePresentation)
  {
    const accepted = await bridge.validateCurvePresentation(presentation);
    if (!state || firstSelected === undefined || !plot) { throw new Error("The selected trace no longer exists."); }
    const shifted = canShift && [...state.selected].some(index =>
      (accepted.shift ?? 0) !== (style(index).shift ?? 0));
    if (shifted)
    {
      for (const index of state.selected)
      {
        const curve = measured[plotIndex].curves[index];
        const offset = accepted.shift ?? 0;
        if (!curve || curve.shiftEnabled === false || curve.points.some(p => p && !Number.isFinite(p[0] + offset)))
        { throw new Error("The selected signal cannot use this shift."); }
      }
    }
    const { visible, ...display } = accepted;
    const styles = { ...state!.styles }; const shown = new Set(state!.visible);
    if (!comparing && run?.archive && run.id && firstSelected !== undefined)
    {
      const prior = { ...style(firstSelected), visible: state!.visible.has(firstSelected) };
      await bridge.stageResultArchivePens(run.id, plotIndex, [...state!.selected], prior, accepted);
      for (const index of state!.selected)
      {
        const current = style(index);
        styles[index] = { ...current,
          ...(index === firstSelected && accepted.bus && { bus: accepted.bus }),
          ...(accepted.markers && { markers: accepted.markers }),
          ...(shifted && { shift: accepted.shift }),
          color: prior.color === accepted.color ? current.color : accepted.color,
          lineStyle: prior.lineStyle === accepted.lineStyle ? current.lineStyle : accepted.lineStyle,
          lineWidth: prior.lineWidth === accepted.lineWidth ? current.lineWidth : accepted.lineWidth };
      }
    }
    else
    {
      for (const index of state.selected)
      {
        const current = style(index);
        styles[index] = { ...display, bus: index === firstSelected ? display.bus : current.bus,
          shift: shifted ? accepted.shift : current.shift, markers: accepted.markers ?? current.markers };
      }
    }
    for (const index of state!.selected) { if (visible) { shown.add(index); } else { shown.delete(index); } }
    const shiftLimits = { ...state.shiftLimits };
    if (shifted) { for (const index of state.selected) { delete shiftLimits[index]; } }
    update({ styles, visible: shown, ...(shifted && { shiftLimits, range: null, rows: state.rows &&
      Object.fromEntries(Object.entries(state.rows).map(([row, data]) => [row, { ...data, range: null }])) }), a: !visible && state!.a && state!.selected.has(state!.a.curve) ? null : state!.a, b: !visible && state!.b && state!.selected.has(state!.b.curve) ? null : state!.b });
    setPropertyDialog(null);
  }
  function stopDrawing() { drawingRequest.current++; setDrawing(undefined); setDrawingRow(undefined); }
  async function commitDrawing(action: DrawingEdit)
  {
    if (!run || !state || pageBusy || comparing) { return; }
    setError("");
    if (!run.archive)
    {
      update({ drawings: localEdit(state.drawings ?? [], action) });
      return;
    }
    if (!run.id) { setError("Missing diagram page."); return; }
    setPageBusy(true);
    try { onResult(await bridge.stageResultArchiveFigure(run.id, plotIndex, run.archive.figureRevision ?? 0, action)); }
    catch (reason) { setError(String(reason)); }
    finally { setPageBusy(false); }
  }
  function select() { setTool("select"); setAutoLabel(false); stopDrawing(); setPendingText(undefined); update({ selected: new Set() }); }
  function armDrawing(kind: DrawingKind)
  {
    const request = ++drawingRequest.current;
    setDrawing(undefined); setDrawingRow(undefined);
    if (drawing?.kind === kind) { return; }
    setTool("select"); setAutoLabel(false); setPendingText(undefined); setError("");
    void bridge.readResultDrawingPen(kind)
      .then((pen) => { if (drawingRequest.current === request) { setDrawing({ kind, pen }); } })
      .catch((reason) => { if (drawingRequest.current === request) { setError(String(reason)); } });
  }
  function legend()
  {
    if (!phasor) { return; }
    session.updatePhasor(vectorLabels(session.getPhasor(), phasor.vectors, phasor.vectors.map((_, index) => index), labelStyle(defaults?.vectorStyle)));
    setAutoLabel(false); stopDrawing(); setPendingText(undefined);
  }
  function openText()
  {
    if (!canAnnotate) { return; }
    setTool("select"); setAutoLabel(false); stopDrawing(); setPendingText(undefined);
    setTextDialog({ draft: textDefault });
  }
  async function stageText(action: ArchiveTextAction)
  {
    if (!run?.archive) { return undefined; }
    if (!run.id || pageBusy) { throw new Error("The current diagram is unavailable."); }
    setPageBusy(true); setError("");
    try { return await bridge.stageResultArchiveText(run.id, plotIndex, action); }
    finally { setPageBusy(false); }
  }
  function startPointer()
  {
    setPendingText(undefined); setAutoLabel(false); stopDrawing(); setError("");
    setPointerId(undefined); setTool("pointer");
  }
  const textTools: ResultTextTools | undefined = canAnnotate && !pageBusy && (tool === "select" || tool === "pointer") && !drawing && !autoLabel ? {
    pending: pendingText,
    open: tool === "select" ? openText : undefined,
    pointer: tool === "pointer" && !comparing ? {
      id: pointerId, choose: setPointerId,
      attach: ({ sample, ...binding }) =>
      {
        if (pointerId === undefined) { return; }
        void stageText({ type: "point", id: pointerId, ...binding }).then(() =>
        {
          session.changeText(plotIndex, pointerId, { ...binding, sample, curvePosition: true, needsAnchor: false, border: true });
          setTool("select"); setPointerId(undefined); setError("");
        }).catch(reason => setError(String(reason)));
      },
    } : undefined,
    place: (point, row, anchor) =>
    {
      if (!pendingText) { return; }
      if (!point.every(Number.isFinite)) { setError("Choose a position within the supported axis range."); return; }
      if (anchor !== undefined && comparing) { setError("Remove comparison curves before attaching a label."); return; }
      const { cursor, ...draft } = pendingText;
      const value = anchor === undefined ? draft : { ...draft, border: true };
      const pointTo = cursor && plot.curves[cursor.curve]?.points[cursor.sample];
      if (cursor && (!pointTo || cursor.curve !== anchor || !state?.visible.has(cursor.curve)
        || (groups && !groups[row ?? 0]?.includes(cursor.curve))))
      {
        setError("Place the annotation in the row containing the visible cursor curve."); return;
      }
      const label = { draft: archiveTextDraft(value), position: point, row: row ?? 0, anchor, pointTo: pointTo ?? undefined };
      void stageText({ type: "insert", label }).then(id =>
      {
        session.addText(plotIndex, value, point, row, id, anchor, cursor && pointTo ? { pointTo, sample: cursor.sample } : undefined);
        setPendingText(undefined); setError("");
      }).catch(reason => setError(String(reason)));
    },
    edit: (annotation) => setTextDialog({ draft: annotation, id: annotation.id }),
    move: (id, position) => { void stageText({ type: "move", id, position })
      .then(() => session.changeText(plotIndex, id, { position })).catch(reason => setError(String(reason))); },
    remove: id => { void stageText({ type: "delete", id })
      .then(() => session.removeText(plotIndex, id)).catch(reason => setError(String(reason))); },
  } : undefined;
  const diagramText = { annotations, tools: textTools };
  function all() { if (plot) { update({ selected: new Set(traces.map((_, index) => index)) }); } }
  function out()
  {
    stopDrawing();
    if (display.length)
    {
      try
      {
        const changes = zoomOutBindings(display);
        for (const change of changes) { session.update(change.index, change.next); }
        setError("");
      }
      catch (reason) { setError(String(reason)); }
      return;
    }
    if (!data || !range || !active) { return; }
    const next = zoomOut(range, data, active);
    if (next !== range) { zoom(next); }
  }
  function cursor(kind: "a" | "b")
  {
    stopDrawing(); setPendingText(undefined);
    setCursors(true);
    if (state?.[kind] || tool === kind) { update({ [kind]: null }); setTool("select"); }
    else { setTool(kind); }
  }
  function zoomIn() { stopDrawing(); setPendingText(undefined); setTool("zoom"); }
  const theme = useTheme();
  const limit = run && evaluationLimit(run);
  const plotBackground = useBlackCanvas("results");
  function help()
  {
    if (helpAvailable) { void onHelp().catch((reason) => setError(String(reason))); }
  }
  const actions = {
    OpenCommand: openArchive, SaveCommand: () => saveArchive(false), SaveAsCommand: () => saveArchive(true),
    TextExportCommand: () => exportResult(false), CsdCommand: exportCsd, PictureCommand: () => exportResult(true),
    WavCommand: exportWav, PrintCommand: printResult, CloseCommand: onClose, CopyCommand: () => clipboard.copy(),
    CopyAllCommand: () => clipboard.copy(true), PasteCommand: clipboard.paste,
    RemoveComparisonCommand: () => { session.removeComparison(plotIndex); setError(""); },
    AllCommand: all, PropertiesCommand: properties, ZoomInCommand: zoomIn, ZoomOutCommand: out,
    WidthCommand: () => setPropertyDialog("width"), VectorStyleCommand: () => setPropertyDialog("vectorStyle"),
    RedrawCommand: () => redraw(value => value + 1), NormalCommand: normal, AxisCommand: () => setAxisDialog(true),
    SeparateCommand: () => arrangeRows("curves"), OutputsCommand: () => arrangeRows("outputs"),
    CollectCommand: () => arrangeRows("collect"), ViewCommand: () => showView(mode === "Table" ? "Curves" : "Table"),
    AxesCommand: () => phasor ? session.updatePhasor({ ...phasorPresentation, showAxes: !axes }) : changeView({ showAxes: !axes }),
    BackgroundCommand: plotBackground.toggle, FrequencySlopeCommand: () => setFrequencySlope(!frequencySlope),
    GridCommand: () => changeView({ showGrid: !grid }),
    RoundXCommand: () => state && changeView({ adjust: [!state.adjust[0], state.adjust[1]] }),
    RoundYCommand: () => state && changeView({ adjust: [state.adjust[0], !state.adjust[1]] }),
    AddCommand: () => setProcessor("add"), EvaluateCommand: () => setProcessor("evaluate"),
    SeriesCommand: () => setSeries(true), SpectrumCommand: () => setSpectrum(fourierSource ?? null),
    HelpCommand: help, AboutCommand: () => setAbout(true), SelectCommand: select,
    ReferenceCommand: () => setGridDialog(true), TextCommand: openText, PointerCommand: startPointer, LegendCommand: legend,
    AutoLabelCommand: () => { stopDrawing(); setPendingText(undefined); setAutoLabel(!autoLabel); },
    LineCommand: () => armDrawing("line"), CircleCommand: () => armDrawing("circle"),
    ListCommand: () => setList(!list), CursorsCommand: () => setCursors(!cursors), PlaybackCommand: () => playback.toggle(playable),
    CancelCommand: () => { setTool("select"); setAutoLabel(false); stopDrawing(); setPendingText(undefined); },
  };
  type ActionCommand = keyof typeof actions;
  function dispatch(command: ActionCommand) { void actions[command](); }
  type Item = Omit<MenuItem, "children"> & { command?: ActionCommand; children?: Item[] };
  function bind({ command, children, ...item }: Item): MenuItem {
    return { ...item, children: children?.map(bind), run: command && actions[command] };
  }
  function controls(command: ControlsCommand) {
    if (command === "TableCommand") { showView("Table"); }
    else if (command === "CurvesCommand") { showView("Curves"); }
    else if (command === "PropertiesCommand") { setAxisDialog(true); }
    else if (command === "AutomaticCommand") {
      if (active) { stopDrawing(); updateView(resetAxis(plot, active, activeAxis)); }
    } else if ("BindingCommand" in command) { activateBinding(command.BindingCommand); }
    else if ("RowCommand" in command) { stopDrawing(); setRowIndex(command.RowCommand); }
    else if ("LaneCommand" in command) { setLaneIndex(command.LaneCommand); }
    else { setLaneIndex(undefined); setAxisKey(command.AxisCommand); }
  }
  function curveCommand(command: CurveCommand) {
    if (command === "PropertiesCommand") { properties(); }
    else if ("BindingCommand" in command) { activateBinding(command.BindingCommand); }
    else if ("ShowCommand" in command) { void showTrace(...command.ShowCommand); }
    else if (state) {
      const [index, checked] = command.SelectCommand;
      const selected = new Set(state.selected);
      if (checked) { selected.add(index); } else { selected.delete(index); }
      update({ selected });
    }
  }
  const unit = nyquistUnit(plot);
  const polar = state?.nyquistPolar ?? false;
  const frequencyColumn = column ?? -1;
  const toolbar = {
    mode, tool, drawing: drawing?.kind, busy: pageBusy, graph, plot: !!plot, digital, smith, phasor: !!phasor, run: !!run,
    comparing, autoLabel, pending: !!pendingText, defaults: !!defaults, canCopy: !!clipboard.canCopy,
    canCopyAll: !!clipboard.canCopyAll, canPaste: !!clipboard.canPaste, working: !!clipboard.working,
    canSave, saveReason, canPrint, selected: firstSelected !== undefined, canArrange, canCollect, nyquist: unit !== undefined,
    axes, grid, black: plotBackground.black, frequencySlope, adjust: state?.adjust, unavailable, limit,
    fourier: !!fourierSource, help: helpAvailable, reference: !!reference, annotations: !!annotations.length, canAnnotate,
    list, cursors, playing: !!playback.active, playable: !!playable, curvesAvailable,
  };
  const catalog: (Omit<Menu, "items"> & { items: Item[] })[] = JSON.parse(results_menus(JSON.stringify(toolbar)));
  const menus: Menu[] = catalog.map(menu => ({ ...menu, items: menu.items.map(bind) }));
  function moveButton(kind: "a" | "b")
  {
    const position = state?.[kind];
    if (!position || !state || !run || !plot?.curves[position.curve]?.points[position.sample]) { return null; }
    return <CursorPosition key={JSON.stringify([run.id, run.sampleRevision, plotIndex, kind, position.curve, position.sample])}
      position={position} kind={kind} plot={plot} state={state} table={run.table}
      frequencyColumn={smith || unit !== undefined ? frequencyColumn : -1}
      disabled={!graph || pageBusy || !state.visible.has(position.curve) || !!pendingText || !!drawing}
      move={next => update({ [kind]: next })} />;
  }
  function readout(kind: "a" | "b")
  {
    const position = state?.[kind]; const curve = position && plot?.curves[position.curve]; const point = position && curve?.points[position.sample];
    const frequency = position && frequencyColumn >= 0 ? run?.table.rows[position.sample]?.[frequencyColumn] : undefined;
    return <section className="result-readout" aria-label={`Cursor ${kind.toUpperCase()} readout`}>
      <button aria-pressed={!!position || tool === kind} disabled={!graph} onClick={() => cursor(kind)}>Cursor {kind.toUpperCase()}</button>
      {moveButton(kind)}
      {point && position && curve ? <dl><dt>Curve</dt><dd>{style(position.curve).title}</dd><dt>Sample</dt><dd>{position.sample + 1}</dd>
        {unit !== undefined ? <ComplexValues point={point} unit={unit} polar={polar} /> : <>
          <dt>{plot.xLabel}</dt><dd title={String(point[0])}>{point[0].toPrecision(10)}</dd>
          <dt>{amplitudeCaption(plot, state!, position.curve)}</dt><dd title={String(point[1])}>{point[1].toPrecision(10)}</dd>
        </>}
        {typeof frequency === "number" && <><dt>Frequency [Hz]</dt><dd title={String(frequency)}>{frequency.toPrecision(10)}</dd></>}
      </dl> : <p>{tool === kind ? "Select a point on a visible curve." : "Not placed"}</p>}
    </section>;
  }
  const a = state?.a && plot?.curves[state.a.curve]?.points[state.a.sample];
  const b = state?.b && plot?.curves[state.b.curve]?.points[state.b.sample];
  const canCompare = (a || b) && unit === undefined && !smith && !digital;
  const allCurves = canCompare && state?.allCursorCurves;
  function ordinate(index: number)
  {
    if (curveAxes(state!, index).y.scale === "decibels") { return "dB"; }
    const name = plot.curves[index].name;
    const symbol = /^([VIP])\(/.exec(name)?.[1];
    return /\[([^\]]+)\]\s*$/.exec(name)?.[1] ?? (symbol === "I" ? "A" : symbol === "P" ? "W" : symbol);
  }
  const sameUnits = state?.a && state.b && ordinate(state.a.curve) === ordinate(state.b.curve);
  return <dialog ref={ref} inert={arranging} className="results-window" aria-labelledby={titleId} aria-modal="true" tabIndex={-1}
    onPointerDownCapture={(event) => { if (showSpectrumMenu && !(event.target as Element).closest("[data-spectrum-menu]")) { setSpectrumMenu(null); } }}
    onCancel={event => { event.preventDefault(); actions.CancelCommand(); }} onKeyDown={event =>
    {
      event.stopPropagation(); trapFocus(event, ref.current!);
      handleHelpKey(event, help);
      if (event.defaultPrevented) { return; }
      const target = event.target as Element;
      const control = event.ctrlKey || event.metaKey;
      const shortcut: ActionCommand | "SuppressCommand" | "ScrollCommand" | "NavigateCommand" | null = JSON.parse(results_shortcut(JSON.stringify({
        key: event.key, control, shift: event.shiftKey, alt: event.altKey, repeat: event.repeat,
        own: target.closest("dialog") === ref.current, editor: target.matches("input:not([type=checkbox]), select, textarea"),
        nested: !!target.closest("[contenteditable], [role=dialog]"), canCopy: toolbar.canCopy, canPaste: toolbar.canPaste,
        navigate: !!(graph && plot && state), scroll: !!(range && data),
      })));
      if (!shortcut) { return; }
      event.preventDefault();
      if (shortcut === "ScrollCommand") { if (range && data) zoom(scrollX(range, data, event.key === "ArrowRight" ? 1 : -1)); }
      else if (shortcut === "NavigateCommand") {
        if (!state) { return; }
        const kind = control ? "b" : "a";
        const position = state[kind];
        update({ [kind]: navigate(plot, state.visible, position, event.key, position ? curveAxes(state, position.curve) : state.axes) });
      } else if (shortcut !== "SuppressCommand") { dispatch(shortcut); }
    }}>
    <Rsx view="ResultsHeader" snapshot={{ title: titleId, page: pageName, engine: run?.engine, theme, busy: pageBusy }}
      send={(command: HeaderCommand) => command === "CloseCommand" ? onClose() : setTheme(command.ThemeCommand)} />
    <MenuBar menus={menus} label="Results menu" />
    <Rsx view="ResultsToolbar" snapshot={toolbar} send={dispatch} />
    <div className="result-page-bar"><ResultPageTabs pages={pages} active={run?.id} busy={pageBusy} onActivate={activatePage} />
      <button disabled={!run || pageBusy} onClick={() => setPageDialog("rename")}>Page name...</button>
      <button disabled={!run || pageBusy} onClick={() =>
      {
        if (!run?.id || pageBusy) { return; }
        setPageBusy(true); void pageAction({ type: "delete", id: run.id }).catch((reason) => setError(String(reason))).finally(() => setPageBusy(false));
      }}>Delete page</button>
      <button disabled={!pages.length || pageBusy} onClick={() => setPageDialog("clear")}>Clear all...</button>
    </div>
    <Rsx view="ResultsControls" snapshot={{
      mode, available: curvesAvailable, diagrams, titles: plots.map(item => item.title),
      bindings: bindings.map(({ index, state, plot }) => ({ index, x: state.axes.x.title, y: state.axes.y.title, names: plot.curves.map(c => c.name) })),
      plot: plotIndex, rows: groups?.length ?? 0, row: rowIndex, axis: plot && !smith ? activeAxis : undefined, digital,
      lane: laneAxis ? laneIndex : undefined, busy: pageBusy,
      lanes: laneAxesAvailable ? plot?.digital?.map((item, index) => digitalAxis(item) ? style(index).title : null) ?? [] : [],
    }} send={controls} />
    <div className="result-print-summary">
      <strong>{pageName}</strong>
      <span>{[phasor ? run?.summary : plot?.title, run?.engine].filter(value => value && value !== pageName).join(" · ")}</span>
      {mode === "Curves" && plot && state && <div className="result-print-legend">
        {traces.map((_, index) =>
        {
          const lane = plot.digital?.[index];
          const members = lane && memberNames(lane, state, index);
          if (!state.visible.has(index) || (digital && !members?.length)) { return null; }
          const { title, color } = style(index);
          return <span key={index} className={`color-${bindingColor(plotIndex, index, overlays)}`} style={{ color: color ?? undefined }}>
            {members?.length ? `${title} (${members.join(", ")})` : title}
          </span>;
        })}
        {overlays.flatMap(peer => peer.plot.curves.map((curve, i) => {
          if (!peer.state.visible.has(i)) { return null; }
          const pen = peer.state.styles[i];
          return <span key={`${peer.index}-${i}`} className={`color-${bindingColor(peer.index, i, display)}`} style={{ color: pen?.color ?? undefined }}>{pen?.title ?? curve.name}</span>;
        }))}
      </div>}
    </div>
    {mode === "Curves" && run?.noiseAnalysis?.diagram === "signalToNoise" && <SnrLimits run={run} />}
    <div className="results-window-body">
      <div className="results-window-content" onContextMenu={(event) =>
      {
        const canvas = (event.target as Element).closest("[data-result-canvas]");
        if (event.defaultPrevented || !(canvas instanceof SVGElement) || pendingText) { return; }
        if (!fourierSource)
        {
          if (textTools?.open) { event.preventDefault(); setCanvasMenu({ source: canvas, x: event.clientX, y: event.clientY }); }
          return;
        }
        event.preventDefault();
        const bounds = canvas.getBoundingClientRect();
        const left = Math.max(8, Math.min(event.clientX || bounds.left, window.innerWidth - 308));
        const top = Math.max(8, Math.min(event.clientY || bounds.top, window.innerHeight - 52));
        setSpectrumMenu({ left, top, source: fourierSource });
      }}>{!run ? <p className="result-no-data">No result pages.</p>
        : phasor ? <RunResults key={run.id} run={run} mode={mode} session={session} textTools={textTools}
          phasorTools={{ helpAvailable, autoLabel: autoLabel ? labelStyle(defaults?.vectorStyle) : undefined, onLabelled: () => setAutoLabel(false), drawing, armDrawing, finishDrawing: stopDrawing }} />
        : digital ? <DigitalResults key={`${run.id}-${plotIndex}`} plot={plot} mode={mode} state={state ?? undefined} cursors={cursors}
          onCursors={digitalCursors => update({ digitalCursors })}
          onEditAxis={() => { setLaneIndex(undefined); setAxisDialog(true); }}
          onEditLane={laneAxesAvailable && !pageBusy && !pendingText ? index => { setLaneIndex(index); setAxisDialog(true); } : undefined}
          text={diagramText} focusable />
        : run.archive && !plot ? <p className="result-no-data">No saved curves on this page.</p>
        : mode === "Table" ? run.archive ? <ArchiveTable key={`${run.id}-${plotIndex}`} plot={measured[plotIndex]} state={state ?? undefined} /> : <RunResults run={run} mode="Table" />
        : plot && state && <ResultCanvas key={`${run.id}-${plotIndex}`} plot={plot} state={canvasState!} tool={tool} axes={axes} grid={grid} text={diagramText} playbackTime={playback.position}
        onDeleteCursor={tool === "select" && !drawing && !pendingText && !pageBusy ? kind => update({ [kind]: null }) : undefined}
        onMoveCursor={(kind, position) => update({ [kind]: position })}
        onAnnotateCursor={textTools?.open && !pendingText && !comparing
          ? (_, cursor) => setTextDialog({ draft: { ...textDefault, border: true }, cursor }) : undefined}
        overlays={overlays} bindingIndex={plotIndex} onActivateBinding={activateBinding}
        drawings={tool === "select" && !pendingText && !comparing && !pageBusy ? {
          tool: drawing, helpAvailable, firstPlot: plotIndex === 0, activeRow: drawingRow, start: setDrawingRow,
          host: () => ref.current, commit: action => void commitDrawing(action), cancel: stopDrawing, error: setError,
        } : undefined}
        groups={groups} onRow={setRowIndex} onAxisProperties={(key) => { setAxisKey(key); setAxisDialog(true); }}
        onProperties={properties}
        onCancelZoom={() => setTool("select")}
        onZoom={(next) => { zoom(next); setTool("select"); }} onPick={(position) =>
        {
          if (tool === "a" || tool === "b") { update({ [tool]: position }); setTool("select"); }
          else { update({ selected: new Set(position ? [position.curve] : []) }); }
        }} />}</div>
      {list && plot && state && <Rsx view="ResultsCurveList" snapshot={{
        busy: pageBusy, selected: [...state.selected], visible: [...state.visible],
        traces: traces.map((_, i) => ({ title: style(i).title, color: style(i).color, palette: bindingColor(plotIndex, i, overlays) })),
        overlays: overlays.map(peer => ({ index: peer.index, title: peer.state.axes.y.title || peer.plot.title,
          traces: peer.plot.curves.map((curve, i) => ({ title: peer.state.styles[i]?.title ?? curve.name,
            color: peer.state.styles[i]?.color, palette: bindingColor(peer.index, i, display) })) })),
      }} send={curveCommand} />}
    </div>
    {cursors && smith && run && <SmithReadout run={run} a={state?.a} b={state?.b}
      polar={state?.smithPolar ?? true} change={smithPolar => update({ smithPolar })}
      tool={tool} pick={cursor} move={moveButton} disabled={!graph || pageBusy} />}
    {cursors && !digital && !smith && <div className="result-cursors" aria-label="Cursor controls">
      {canCompare && <button className="cursor-view" aria-pressed={!!allCurves}
        onClick={() => update({ allCursorCurves: !allCurves })}>{allCurves ? "Selected curves" : "All curves"}</button>}
      {allCurves && state ? <CursorGrid plot={plot} state={state} a={a} b={b} frequency={frequencySlope} /> : <>
      {readout("a")}{readout("b")}
      {unit !== undefined
        ? <NyquistReadout a={a} b={b} unit={unit} polar={polar} change={nyquistPolar => update({ nyquistPolar })} />
        : a && b && <section className="result-readout" aria-label="Cursor differences"><strong>B − A</strong>
          {state?.b && supportsShift(state.b.curve) && <button className="align-cursors" disabled={!graph || pageBusy || a[0] === b[0]}
            title="Move the entire curve under B to the X coordinate of A" onClick={() => void align()}>Shift B to A</button>}
          <dl><dt>ΔX</dt><dd>{(b[0] - a[0]).toPrecision(10)}</dd><dt>ΔY</dt><dd>{sameUnits ? (b[1] - a[1]).toPrecision(10) : "—"}</dd>
            {frequencySlope && <FrequencySlope dx={b[0] - a[0]} dy={sameUnits ? b[1] - a[1] : NaN} />}
          </dl>
        </section>}
      </>}
    </div>}
    <Rsx view="ResultsFooter" snapshot={{
      review: run?.postProcessor?.trajectory ? undefined : run?.postProcessor?.errors[0], unavailable, error, saved: exportedCsd,
      drawing: phasor ? undefined : drawing?.kind, tool, pointer: pointerId !== undefined, pending: !!pendingText,
      summary: run?.summary, width: defaults && widthChoices[defaults.curveWidth],
      vector: defaults && vectorChoices[(phasor ? labelStyle(defaults.vectorStyle) : defaults.vectorStyle) - 1],
      comparing, message: clipboard.message,
    }} send={dispatch} />
    {textDialog && <ResultTextDialog key={textDialog.id ?? "new"} initial={textDialog.draft} linked={!!textDialog.cursor || annotations.some(label => label.id === textDialog.id && label.curvePosition)} editing={textDialog.id !== undefined}
      helpAvailable={helpAvailable} onCancel={() => setTextDialog(undefined)} onAccept={async (value) =>
      {
        if (textOwner.current !== textDialog) { return; }
        if (textDialog.id === undefined) { setPendingText({ ...value, cursor: textDialog.cursor }); }
        else
        {
          await stageText({ type: "edit", id: textDialog.id, draft: archiveTextDraft(value) });
          session.changeText(plotIndex, textDialog.id, { ...value, dotted: value.border && textDialog.draft.dotted });
        }
        setTextDefault({ ...initialResultText, font: value.font, background: value.background, border: value.border });
        setTextDialog(undefined);
      }} />}
    {canvasMenu && <ResultObjectMenu position={canvasMenu} label="Diagram text tools" onClose={() => setCanvasMenu(null)}
      actions={[{ label: "Text...", run: openText }]} />}
    {pageDialog && <ResultPageDialog kind={pageDialog} name={pageName} helpAvailable={helpAvailable} onHelp={onHelp} onCancel={() => setPageDialog(null)} onSubmit={(name) => pageAction(pageDialog === "rename" ? { type: "rename", name } : { type: "clear" })} />}
    {series && fourierSource && <FourierSeriesDialog source={fourierSource} helpAvailable={helpAvailable} onHelp={onHelp} onClose={() => setSeries(false)} onDraw={(status) => { setSeries(false); pageFocus.current = true; onResult(status); }} />}
    {showSpectrumMenu && <div className="menu-popup" role="menu" aria-label="Selected curve" data-spectrum-menu
      onBlur={(event) => { if (!event.currentTarget.contains(event.relatedTarget)) { setSpectrumMenu(null); } }}
      style={{ left: spectrumMenu.left, top: spectrumMenu.top }}>
      <button type="button" role="menuitem" ref={(node) => node?.focus()}
        onKeyDown={(event) =>
        {
          if (event.key === "Escape")
          {
            event.preventDefault(); event.stopPropagation();
            ref.current?.querySelector<SVGElement>("[data-result-canvas]")?.focus();
          }
        }} onClick={() =>
        {
          setSpectrumMenu(null); ref.current?.querySelector<SVGElement>("[data-result-canvas]")?.focus();
          setSpectrum(spectrumMenu.source);
        }}>Fourier Spectrum...</button>
      {textTools?.open && <button type="button" role="menuitem" onClick={() => { setSpectrumMenu(null); openText(); }}>Text...</button>}
    </div>}
    {processor && run?.id && state && <PostProcessorDialog mode={processor} run={run} pageName={pageName}
      plot={plotIndex} labels={traces.map((trace, i) => ({ name: trace.name, title: style(i).title }))}
      helpAvailable={helpAvailable} onHelp={onHelp} onCancel={() => setProcessor(undefined)}
      onApply={(status, indexes, change) =>
      {
        // Renames and removals can shift indexes. Let reconcileRun follow the
        // remaining channels by name, including cursors and attached labels.
        const append = change === "insert" && !run.postProcessor?.acSignals;
        if ((change === "show" || append) && status.result && status.result.id === run.id)
        {
          session.acceptCurves(status.result, plotIndex, state, indexes, traces.length);
        }
        if (change === "replace") { setRowIndex(0); }
        setProcessor(undefined); setMode("Curves"); setError(""); onResult(status);
        if (run.postProcessor && change !== "show")
        {
          void onProjectChange().catch(reason => setError("Function changes applied, but refreshing the circuit failed. " + String(reason)));
        }
      }} />}
    {spectrum && <FrequencySpectrumDialog source={spectrum} helpAvailable={helpAvailable} onHelp={onHelp} onClose={() => setSpectrum(null)}
      onResult={(status) => { setSpectrum(null); pageFocus.current = true; onResult(status); }} />}
    {gridDialog && reference && <GridDialog bindings={bindings} slots={reference} visible={grid}
      helpAvailable={helpAvailable} onHelp={onHelp} onCancel={() => setGridDialog(false)} onSubmit={applyGrid} />}
    {axisDialog && plot && active && <AxisDialog axis={activeAxis} lane={laneAxis ? lane : undefined}
      amplitudeLimits={amplitude ? amplitudeLimits : undefined}
      presentation={laneAxis ?? stagedAxis(plot, overlays.length ? canvasState! : active, activeAxis)} imported={!!laneAxis || importedAxis}
      helpAvailable={helpAvailable} onHelp={onHelp} onCancel={() => setAxisDialog(false)} onSubmit={acceptAxis} />}
    {propertyDialog === "curve" && state && firstSelected !== undefined && <CurvePresentationDialog
      analog={!digital && !plot.harmonicStems && (!run?.archive || comparing || !!plot.curves[firstSelected]?.markers)}
      members={plot.digital?.[firstSelected]?.members}
      shiftEnabled={canShift}
      presentation={{ ...style(firstSelected), visible: state.visible.has(firstSelected) }} imported={!!run?.archive && !comparing} colorIndex={firstSelected} count={state.selected.size} helpAvailable={helpAvailable} onHelp={onHelp} onCancel={() => setPropertyDialog(null)} onSubmit={acceptPresentation} />}
    {propertyDialog && propertyDialog !== "curve" && defaults && <DefaultPresentationDialog kind={propertyDialog}
      defaults={phasor ? { ...defaults, vectorStyle: labelStyle(defaults.vectorStyle) } : defaults}
      helpAvailable={helpAvailable} onHelp={onHelp} onCancel={() => setPropertyDialog(null)} onSubmit={async (value) =>
    {
      const accepted = await bridge.changeResultDefaults({ type: propertyDialog, value }); setDefaults(accepted); setPropertyDialog(null);
    }} />}
    {about && <AboutDialog onClose={() => setAbout(false)} />}
  </dialog>;
}
