import { HarmonicAnalysis } from "./HarmonicAnalysis";
import { PeriodicAnalysis } from "./PeriodicAnalysis";
import { SymbolicAnalysis } from "./SymbolicAnalysis";
import { DigitalAnalysis } from "./DigitalAnalysis";
import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import { NetlistSurface, NetlistInputCommand as Input } from "../wasm.ts";
import { Rsx } from "../instruments/Rsx";
import { NodalVoltages } from "./NodalVoltages";
import { AnalysisParametersDialog } from "../analysis-parameters/AnalysisParametersDialog";
import { TemperatureDialog } from "../temperature-analysis/TemperatureDialog";
import { DcTransferDialog } from "../dc-transfer-analysis/DcTransferDialog";
import { AcTransferDialog } from "../ac-transfer-analysis/AcTransferDialog";
import { NoiseResults } from "./NoiseResults";
import { AcTransferResults } from "./AcTransferResults";
import { TransientDialog } from "../transient-analysis/TransientDialog";
import { TransientResults } from "./TransientResults";
import { defaultAc, defaultDc, defaultTemperature, defaultTransient } from "../analysis";
import { TransferResults } from "./TransferResults";
import { AcNodalDialog } from "../ac-nodal-analysis/AcNodalDialog";
import { MenuBar } from "../MenuBar";
import { Dialog } from "../shared/Dialog";
import { Icon } from "../Icon";
import type { NetlistEditorController } from "./controller";
import { NETLIST_CLIPBOARD_IDLE_MS } from "./controller";
import { NetlistFindWindow } from "./NetlistFindWindow";
import { netlistToolbar } from "./toolbar";
import { netlistMenus } from "./menus";
import { hasNetlistModal } from "./modal";
import { offsets, shortcut, textareaSelection, textareaText } from "./selection";
import "./netlist-editor.css";

type Command =
  | { type: "ToggleDockCommand" | "CloseCommand" | "DismissFindingsCommand" | "FinishModalCommand" }
  | { type: "ToolbarCommand"; index: number }
  | { type: "ShowFindingCommand"; row: number; target: number };

interface Props
{
  controller: NetlistEditorController;
  docked: boolean;
  onToggleDock: () => void;
  onClose: () => void;
  onOptions: () => Promise<void>;
  onMode: () => Promise<void>;
  onPrinterSetup: (request: import("./types").NetlistPrinterSetupRequest) => Promise<void>;
  onPrint: (request: import("./types").NetlistPrintRequest) => Promise<void>;
}

export function NetlistEditorWindow({ controller, docked, onToggleDock, onClose, onOptions, onMode, onPrinterSetup, onPrint }: Props)
{
  const state = useSyncExternalStore(controller.subscribe, controller.getSnapshot);
  const owner = state.transfer;
  const ref = useRef<HTMLElement>(null);
  const textarea = useRef<HTMLTextAreaElement>(null);
  // The slot mounts asynchronously. Replay initial focus and selection once it exists.
  const [sourceReady, setSourceReady] = useState(false);
  const mountSource = useCallback((element: HTMLTextAreaElement | null) => {
    textarea.current = element;
    setSourceReady(!!element);
  }, []);
  const [surface] = useState(() => new NetlistSurface());
  useEffect(() => () => surface.free(), [surface]);
  const titleId = useId();
  const closed = useRef(false);
  const [timing, setTiming] = useState(defaultTransient);
  const [acSweep, setAcSweep] = useState(defaultAc);
  const [temperatures, setTemperatures] = useState(defaultTemperature);
  const [dc, setDc] = useState({ settings: defaultDc, tab: 0 });
  const [acOpen, setAcOpen] = useState(false);
  const [frequency, setFrequency] = useState("1k");
  const [findFocus, setFindFocus] = useState(0);
  useEffect(() =>
  {
    const refresh = () => { void controller.refreshClipboard(); };
    refresh();
    const timer = window.setInterval(refresh, NETLIST_CLIPBOARD_IDLE_MS);
    window.addEventListener("focus", refresh);
    return () => { window.clearInterval(timer); window.removeEventListener("focus", refresh); };
  }, [controller]);
  useEffect(() => { if (!acOpen && !state.busy && !hasNetlistModal(state.info) && !state.info.pendingAction && !state.info.search.open && !state.info.search.replaceOpen) { textarea.current?.focus(); } },
    [sourceReady, controller, acOpen, state.busy, state.info.modalRequest, state.info.optionsRequest, state.info.pendingAction, state.info.generation, state.info.search.open, state.info.search.replaceOpen]);
  useEffect(() => { if (state.closed && !closed.current) { closed.current = true; onClose(); } }, [state.closed, onClose]);
  useLayoutEffect(() => surface.reset(), [surface, state.info.generation]);
  useLayoutEffect(() =>
  {
    if (acOpen || state.busy || hasNetlistModal(state.info) || state.info.pendingAction || state.info.openReady || !state.restoredSelection || state.body !== state.info.text) { return; }
    const selection = textareaSelection(state.info.text, state.restoredSelection);
    textarea.current?.focus();
    textarea.current?.setSelectionRange(selection.start, selection.end);
  }, [sourceReady, acOpen, state.busy, state.info.modalRequest, state.info.optionsRequest, state.info.pendingAction, state.info.openReady, state.restoredSelection, state.body, state.info.text]);
  function rememberSelection(element: HTMLTextAreaElement, beforeInput = false) {
    controller.select(offsets(surface.remember(controller.getSnapshot().body, element, beforeInput)));
  }
  function clipboard(action: Input.Copy | Input.Cut | Input.Paste) {
    if (textarea.current) rememberSelection(textarea.current);
    switch (action) {
      case Input.Copy: return controller.copy();
      case Input.Cut: return controller.cut();
      case Input.Paste: return controller.paste();
    }
  }
  const pasteInEditor = () => clipboard(Input.Paste);
  const copyInEditor = () => clipboard(Input.Copy);
  function openSearch(mode: "find" | "replace")
  {
    if (!controller.canSelectAll) { return; }
    setFindFocus((value) => value + 1);
    controller.command({ type: mode === "find" ? "openFind" : "openReplace" });
  }
  useLayoutEffect(() => {
    const panel = ref.current!;
    const fit = () => surface.fit(panel, docked);
    fit();
    if (docked) return;
    const observer = new ResizeObserver(fit);
    observer.observe(panel);
    window.addEventListener("resize", fit);
    return () => { observer.disconnect(); window.removeEventListener("resize", fit); };
  }, [docked, surface]);
  const question = state.info.pendingAction;
  const blocked = state.busy || question !== null || state.info.openReady || hasNetlistModal(state.info);
  const menus = netlistMenus({ controller, acNodal: () => setAcOpen(true), copy: copyInEditor,
    cut: () => clipboard(Input.Cut),
    paste: pasteInEditor, search: openSearch, options: onOptions, mode: onMode, printerSetup: onPrinterSetup, print: onPrint });
  const canUndo = state.info.canUndo || state.pendingEdits > 0 || state.body !== state.info.text;
  const toolbar = netlistToolbar(controller, copyInEditor, pasteInEditor);
  const compilation = state.info.compilation;
  function send(command: Command) {
    switch (command.type) {
      case "ToggleDockCommand": return onToggleDock();
      case "CloseCommand": return controller.close();
      case "ToolbarCommand": return toolbar[command.index]?.run?.();
      case "DismissFindingsCommand": return controller.dismissFindings();
      case "FinishModalCommand": return controller.finishModal();
      case "ShowFindingCommand": {
        const target = state.findings?.[command.row]?.targets[command.target];
        if (target) controller.showFinding(target);
      }
    }
  }
  return <>
    <section ref={ref} className="netlist-editor-window island" role="dialog" aria-labelledby={titleId} aria-busy={state.busy}
      data-docked={docked} onKeyDown={event => {
        event.stopPropagation();
        const target = event.target as HTMLElement;
        const source = textarea.current;
        const focus = target === source ? "source"
          : target.isContentEditable || target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement
          ? "otherEditable" : "menu";
        const command = shortcut(event.nativeEvent, focus,
          source && target === source ? source.selectionStart !== source.selectionEnd : controller.canDelete);
        if (command === undefined) return;
        event.preventDefault();
        switch (command) {
          case Input.Close: return controller.close();
          case Input.Help: if (!event.repeat) controller.help(); return;
          case Input.Print: return controller.openPrint(onPrint);
          case Input.SearchAgain: return controller.searchAgain();
          case Input.Find: return openSearch("find");
          case Input.Replace: return openSearch("replace");
          case Input.SelectAll: return controller.selectAll();
          case Input.Delete:
            if (source && source === target) rememberSelection(source);
            return controller.deleteSelection();
          case Input.Paste: return pasteInEditor();
          case Input.Copy: return controller.copy();
          case Input.Cut: return controller.cut();
          case Input.Undo: if (!blocked && canUndo) controller.command({ type: "undo" }); return;
          case Input.Save: if (!blocked) controller.command({ type: "save" }); return;
          case Input.Open: if (!blocked) controller.command({ type: "openFile" }); return;
          case Input.New: if (!blocked) controller.command({ type: "new" }); return;
          case Input.BlockRedo: case Input.Suppress: return;
        }
      }}>
      <header className="netlist-editor-heading" tabIndex={docked ? undefined : 0} aria-label={docked ? undefined : "Move Netlist Editor"}
        onPointerDown={event => { if (!docked) surface.start(event.currentTarget, event.nativeEvent); }}
        onPointerMove={event => surface.drag(ref.current!, event.nativeEvent)}
        onPointerUp={() => surface.finish()} onLostPointerCapture={() => surface.finish()}
        onKeyDown={event => {
          if (!docked && event.target === event.currentTarget) surface.nudge(ref.current!, event.nativeEvent);
        }}>
        <h2 id={titleId}>Netlist Editor</h2>
        <Rsx view="NetlistEditorControls"
          snapshot={{ docked, blocked, canClose: controller.canClose }}
          send={send} />
      </header>
      <MenuBar menus={menus} label="Netlist Editor menu" />
      <Rsx view="NetlistEditorWindow"
        snapshot={{
          toolbar: toolbar.map(({ id, label, title, disabled }) => ({ id, label, title, disabled })),
          fileName: state.info.fileName,
          modified: state.info.modified || state.body !== state.info.text,
          blocked,
          busy: state.busy,
          error: state.error,
          pendingEdits: state.pendingEdits,
          findings: state.findings,
          warningsVisible: state.info.warningsVisible,
          compilation: compilation?.success && (!compilation.voltages || state.voltages)
            && (!compilation.transfer || state.transfer) ? compilation.message : null,
          fileOutcome: state.info.fileOutcome,
          search: state.info.search.outcome,
          query: state.info.search.options.query,
          replacementCount: state.info.search.replacementCount,
          modal: state.info.parameters ? "parameters" : hasNetlistModal(state.info) ? "external" : null,
        }}
        send={send}
        slots={{
          ...Object.fromEntries(toolbar.map(button => [button.id, <Icon name={button.icon} />])),
          voltages: state.voltages && <NodalVoltages ac={state.ac} rows={state.voltages} close={() => controller.dismissVoltages()} />,
          source: <textarea key={state.info.generation} ref={mountSource} aria-label="Netlist source" spellCheck={false} wrap="off" disabled={blocked} readOnly={state.info.readOnly}
              onCut={event => { event.preventDefault(); clipboard(Input.Cut); }}
              onCopy={event => { event.preventDefault(); clipboard(Input.Copy); }}
              onPaste={event => { event.preventDefault(); clipboard(Input.Paste); }}
              value={textareaText(state.body)} onSelect={event => rememberSelection(event.currentTarget)}
              onBeforeInput={event => {
                const command = surface.intercept((event.nativeEvent as InputEvent).inputType ?? "");
                if (command === undefined) return rememberSelection(event.currentTarget, true);
                if (event.nativeEvent.cancelable) {
                  event.preventDefault();
                  if (command === Input.Undo && !blocked) controller.command({ type: "undo" });
                }
              }}
              onChange={event => {
                const command = surface.intercept((event.nativeEvent as InputEvent).inputType ?? "");
                if (command === undefined) return controller.edit(event.currentTarget.value, offsets(surface.previous()));
                event.currentTarget.value = textareaText(controller.getSnapshot().body);
                if (command === Input.Undo && !blocked) controller.command({ type: "undo" });
              }} />,
        }}
      />
      {(state.info.search.open || state.info.search.replaceOpen) && <NetlistFindWindow controller={controller} focusRequest={findFocus} onOpen={openSearch} />}
    </section>
    {state.info.parameters && <AnalysisParametersDialog initial={state.info.parameters}
      onNetlistChange={(request, action) => controller.finishParameters(request, action)} />}
    {!question && owner?.type === "harmonic" && <HarmonicAnalysis data={owner.data} busy={state.busy}
      run={settings => controller.analyze({ family: "harmonic", settings }, owner)}
      close={() => { if (!controller.getSnapshot().busy && controller.getSnapshot().transfer === owner) { controller.dismissTransfer(); } }} />}
    {!question && owner?.type === "periodic" && <PeriodicAnalysis data={owner.data} busy={state.busy}
      run={settings => controller.analyze({ family: "periodic", settings }, owner)}
      close={() => { if (!controller.getSnapshot().busy && controller.getSnapshot().transfer === owner) { controller.dismissTransfer(); } }} />}
    {!question && owner?.type === "symbolic" && <SymbolicAnalysis data={owner.data} busy={state.busy}
      run={settings => controller.analyze({ family: "symbolic", settings }, owner)}
      close={() => { if (!controller.getSnapshot().busy && controller.getSnapshot().transfer === owner) { controller.dismissTransfer(); } }} />}
    {!question && owner?.type === "digital" && <DigitalAnalysis data={owner.data} busy={state.busy}
      run={settings => controller.analyze({ family: "digital", settings }, owner)}
      close={() => { if (!controller.getSnapshot().busy && controller.getSnapshot().transfer === owner) { controller.dismissTransfer(); } }} />}
    {!question && state.transfer?.type === "transientSettings" && <TransientDialog
      settings={timing} busy={state.busy} helpAvailable={controller.canHelp} onHelp={() => controller.help()}
      onSubmit={async settings =>
      {
        const error = await controller.transient(settings);
        if (!error) { setTiming(settings); }
        return error;
      }}
      onCancel={() => controller.dismissTransfer()} />}
    {!question && state.transfer?.type === "transientResults" && <TransientResults
      data={state.transfer} close={() => controller.dismissTransfer()} />}
    {!question && state.transfer?.type === "acSettings" && <AcTransferDialog
      settings={acSweep} busy={state.busy} helpAvailable={controller.canHelp} onHelp={() => controller.help()}
      onSubmit={async settings =>
      {
        const error = await controller.acTransfer(settings);
        if (!error) { setAcSweep(settings); }
        return error;
      }}
      onCancel={() => controller.dismissTransfer()} />}
    {!question && state.transfer?.type === "noiseResults" && <NoiseResults
      data={state.transfer} close={() => controller.dismissTransfer()} />}
    {!question && state.transfer?.type === "acResults" && <AcTransferResults
      data={state.transfer} close={() => controller.dismissTransfer()} />}
    {!question && state.transfer?.type === "temperatureSettings" && <TemperatureDialog
      settings={temperatures} busy={state.busy} helpAvailable={controller.canHelp} onHelp={() => controller.help()}
      onSubmit={async settings =>
      {
        const error = await controller.temperature(settings);
        if (!error) { setTemperatures(settings); }
        return error;
      }}
      onCancel={() => controller.dismissTransfer()} />}
    {!question && state.transfer?.type === "settings" && <DcTransferDialog
      sources={state.transfer.sources} settings={dc.settings} initialTab={dc.tab} busy={state.busy}
      helpAvailable={controller.canHelp} onHelp={() => controller.help()}
      onSubmit={async (settings, tab) =>
      {
        const error = await controller.dcTransfer(settings);
        if (!error) { setDc({ settings, tab }); }
        return error;
      }}
      onCancel={() => controller.dismissTransfer()} />}
    {!question && (state.transfer?.type === "results" || state.transfer?.type === "temperatureResults") && <TransferResults
      data={state.transfer} close={() => controller.dismissTransfer()} />}
    {acOpen && !question && <AcNodalDialog frequency={frequency} busy={state.busy}
      helpAvailable={controller.canHelp} onHelp={() => controller.help()}
      onSubmit={async (input) =>
      {
        const error = await controller.calculateAcVoltages(input);
        if (!error) { setFrequency(input); setAcOpen(false); }
        return error;
      }}
      onCancel={() => setAcOpen(false)} />}
    {question && <Dialog title={question === "new" ? "New netlist" : question === "open" ? "Open netlist" : "Close Netlist Editor"} busy={state.busy} error={state.error} helpAvailable={false} showHelp={false}
      submitLabel="Save" onSubmit={() => controller.command({ type: "save" })}
      onCancel={() => controller.command({ type: "cancelQuestion" })}
      actions={<button type="button" disabled={state.busy} onClick={() => controller.command({ type: "discardQuestion" })}>Discard changes</button>}>
      <p>{question === "new" ? "Save changes before creating a new netlist?" : question === "open" ? "Save changes before opening another netlist?" : "Save changes before closing the Netlist Editor?"}</p>
    </Dialog>}
  </>;
}
