import { HarmonicAnalysis } from "./HarmonicAnalysis";
import { PeriodicAnalysis } from "./PeriodicAnalysis";
import { SymbolicAnalysis } from "./SymbolicAnalysis";
import { DigitalAnalysis } from "./DigitalAnalysis";
import { useEffect, useId, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import type { PointerEvent } from "react";
import { ercSummary } from "./erc";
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
import type { NetlistSelection } from "./types";
import { netlistToolbar } from "./toolbar";
import { netlistMenus } from "./menus";
import { hasNetlistModal } from "./modal";
import { printShortcut } from "./selection";
import { closeShortcut, copyShortcut, cutInput, cutShortcut, deleteShortcut, findShortcut, helpShortcut, historyInput, historyShortcut, pasteInput, pasteKeyAction, replaceShortcut, searchAgainShortcut, selectAllShortcut, sourceSelection, textareaSelection, textareaText } from "./selection";
import "./netlist-editor.css";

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
  const beforeEditSelection = useRef<NetlistSelection>({ start: 0, end: 0 });
  const pendingEditSelection = useRef<NetlistSelection | null>(null);
  const titleId = useId();
  const closed = useRef(false);
  const [timing, setTiming] = useState(defaultTransient);
  const [acSweep, setAcSweep] = useState(defaultAc);
  const [temperatures, setTemperatures] = useState(defaultTemperature);
  const [dc, setDc] = useState({ settings: defaultDc, tab: 0 });
  const [acOpen, setAcOpen] = useState(false);
  const [frequency, setFrequency] = useState("1k");
  const [findFocus, setFindFocus] = useState(0);
  const [position, setPosition] = useState({ x: 60, y: 90 });
  const drag = useRef<{ id: number; x: number; y: number } | null>(null);
  useEffect(() =>
  {
    const refresh = () => { void controller.refreshClipboard(); };
    refresh();
    const timer = window.setInterval(refresh, NETLIST_CLIPBOARD_IDLE_MS);
    window.addEventListener("focus", refresh);
    return () => { window.clearInterval(timer); window.removeEventListener("focus", refresh); };
  }, [controller]);
  useEffect(() => { if (!acOpen && !state.busy && !hasNetlistModal(state.info) && !state.info.pendingAction && !state.info.search.open && !state.info.search.replaceOpen) { textarea.current?.focus(); } },
    [controller, acOpen, state.busy, state.info.modalRequest, state.info.optionsRequest, state.info.pendingAction, state.info.generation, state.info.search.open, state.info.search.replaceOpen]);
  useEffect(() => { if (state.closed && !closed.current) { closed.current = true; onClose(); } }, [state.closed, onClose]);
  useEffect(() => { beforeEditSelection.current = { start: 0, end: 0 }; pendingEditSelection.current = null; }, [state.info.generation]);
  useLayoutEffect(() =>
  {
    if (acOpen || state.busy || hasNetlistModal(state.info) || state.info.pendingAction || state.info.openReady || !state.restoredSelection || state.body !== state.info.text) { return; }
    const selection = textareaSelection(state.info.text, state.restoredSelection);
    textarea.current?.focus();
    textarea.current?.setSelectionRange(selection.start, selection.end);
  }, [acOpen, state.busy, state.info.modalRequest, state.info.optionsRequest, state.info.pendingAction, state.info.openReady, state.restoredSelection, state.body, state.info.text]);
  function rememberSelection(element: HTMLTextAreaElement)
  {
    beforeEditSelection.current = sourceSelection(controller.getSnapshot().body, { start: element.selectionStart, end: element.selectionEnd });
    controller.select(beforeEditSelection.current);
  }
  function pasteInEditor()
  {
    if (textarea.current) { rememberSelection(textarea.current); }
    controller.paste();
  }
  function copyInEditor()
  {
    if (textarea.current)
    {
      rememberSelection(textarea.current);
    }
    controller.copy();
  }
  function openSearch(mode: "find" | "replace")
  {
    if (!controller.canSelectAll) { return; }
    setFindFocus((value) => value + 1);
    controller.command({ type: mode === "find" ? "openFind" : "openReplace" });
  }
  function move(x: number, y: number)
  {
    const bounds = ref.current?.getBoundingClientRect();
    setPosition({ x: Math.max(0, Math.min(window.innerWidth - (bounds?.width ?? 760), x)),
      y: Math.max(0, Math.min(window.innerHeight - (bounds?.height ?? 480), y)) });
  }
  useLayoutEffect(() =>
  {
    // Keep the floating position independent of changes to the docked grid.
    if (docked) { drag.current = null; return; }
    const fit = () => setPosition((current) =>
    {
      const bounds = ref.current?.getBoundingClientRect();
      return { x: Math.max(0, Math.min(window.innerWidth - (bounds?.width ?? 760), current.x)),
        y: Math.max(0, Math.min(window.innerHeight - (bounds?.height ?? 480), current.y)) };
    });
    fit();
    const observer = new ResizeObserver(fit);
    if (ref.current) { observer.observe(ref.current); }
    window.addEventListener("resize", fit);
    return () => { observer.disconnect(); window.removeEventListener("resize", fit); };
  }, [docked]);
  function startMove(event: PointerEvent<HTMLElement>)
  {
    if (docked || event.button !== 0 || !event.isPrimary || (event.target as Element).closest("button")) { return; }
    event.preventDefault(); event.currentTarget.focus();
    drag.current = { id: event.pointerId, x: event.clientX - position.x, y: event.clientY - position.y };
    event.currentTarget.setPointerCapture(event.pointerId);
  }
  const question = state.info.pendingAction;
  const blocked = state.busy || question !== null || state.info.openReady || hasNetlistModal(state.info);
  const menus = netlistMenus({ controller, acNodal: () => setAcOpen(true), copy: copyInEditor,
    cut: () =>
    {
      if (textarea.current)
      {
        rememberSelection(textarea.current);
      }
      controller.cut();
    },
    paste: pasteInEditor, search: openSearch, options: onOptions, mode: onMode, printerSetup: onPrinterSetup, print: onPrint });
  const canUndo = state.info.canUndo || state.pendingEdits > 0 || state.body !== state.info.text;
  return <>
    <section ref={ref} className="netlist-editor-window island" role="dialog" aria-labelledby={titleId} aria-busy={state.busy}
      data-docked={docked} style={docked ? undefined : { left: position.x, top: position.y }} onKeyDown={(event) =>
      {
        event.stopPropagation();
        const target = event.target as HTMLElement;
        if (closeShortcut(event.nativeEvent))
        {
          event.preventDefault(); controller.close(); return;
        }
        if (helpShortcut(event.nativeEvent))
        {
          event.preventDefault(); if (!event.repeat) { controller.help(); } return;
        }
        if (printShortcut(event.nativeEvent))
        {
          event.preventDefault();
          controller.openPrint(onPrint);
          return;
        }
        if (searchAgainShortcut(event.nativeEvent))
        {
          event.preventDefault(); controller.searchAgain(); return;
        }
        if (findShortcut(event.nativeEvent))
        {
          event.preventDefault(); openSearch("find"); return;
        }
        if (replaceShortcut(event.nativeEvent))
        {
          event.preventDefault(); openSearch("replace"); return;
        }
        const focus = target === textarea.current ? "source"
          : target.isContentEditable || ["INPUT", "TEXTAREA"].includes(target.tagName) ? "otherEditable" : "menu";
        if (selectAllShortcut(event.nativeEvent, focus))
        {
          event.preventDefault(); controller.selectAll(); return;
        }
        if (deleteShortcut(event.nativeEvent, focus,
          focus === "source" ? target === textarea.current && textarea.current.selectionStart !== textarea.current.selectionEnd : controller.canDelete))
        {
          event.preventDefault();
          if (focus === "source" && textarea.current) { rememberSelection(textarea.current); }
          controller.deleteSelection(); return;
        }
        const pasteAction = pasteKeyAction(event, focus);
        if (pasteAction)
        {
          if (pasteAction === "paste") { event.preventDefault(); pasteInEditor(); }
          return;
        }
        if (copyShortcut(event))
        {
          event.preventDefault(); controller.copy(); return;
        }
        if (cutShortcut(event))
        {
          event.preventDefault(); controller.cut(); return;
        }
        const history = historyShortcut(event);
        if (history)
        {
          event.preventDefault();
          if (history === "undo" && !blocked && canUndo) { controller.command({ type: "undo" }); }
          return;
        }
        if ((event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && ["s", "n", "o"].includes(event.key.toLowerCase()))
        {
          event.preventDefault(); if (!blocked) { controller.command({ type: event.key.toLowerCase() === "s" ? "save" : event.key.toLowerCase() === "o" ? "openFile" : "new" }); } return;
        }
        if ((event.ctrlKey || event.metaKey) && ["n", "o", "s", "p", "f", "h"].includes(event.key.toLowerCase())) { event.preventDefault(); }
      }}>
      <header className="netlist-editor-heading" tabIndex={docked ? undefined : 0} aria-label={docked ? undefined : "Move Netlist Editor"} onPointerDown={startMove}
        onPointerMove={(event) => { if (drag.current?.id === event.pointerId) { move(event.clientX - drag.current.x, event.clientY - drag.current.y); } }}
        onPointerUp={() => { drag.current = null; }} onLostPointerCapture={() => { drag.current = null; }}
        onKeyDown={(event) =>
        {
          if (docked || event.target !== event.currentTarget || !event.key.startsWith("Arrow")) { return; }
          event.preventDefault(); const step = event.shiftKey ? 32 : 8;
          move(position.x + (event.key === "ArrowRight" ? step : event.key === "ArrowLeft" ? -step : 0),
            position.y + (event.key === "ArrowDown" ? step : event.key === "ArrowUp" ? -step : 0));
        }}>
        <h2 id={titleId}>Netlist Editor</h2>
        <button type="button" className="netlist-toggle-dock" disabled={blocked}
          aria-label={docked ? "Undock Netlist Editor" : "Dock Netlist Editor"}
          onMouseDown={event => event.preventDefault()} onClick={onToggleDock}>
          <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.25">
            <path d={docked ? "M7 3H2v11h11V9 M8 8l6-6 M8 2h6v6" : "M2 2h12v12H2z M2 6h12 M6 6v8"} />
          </svg>
          {docked ? "Undock" : "Dock"}
        </button>
        <button type="button" disabled={!controller.canClose} aria-label="Close Netlist Editor" onClick={() => controller.close()}>×</button>
      </header>
      <MenuBar menus={menus} label="Netlist Editor menu" />
      <div className="netlist-editor-toolbar" role="toolbar" aria-label="Netlist Editor toolbar">
        {netlistToolbar(controller, copyInEditor, pasteInEditor).map((button) =>
          <button key={button.id} type="button" data-control={`NetlistEditor.BtnPanel.${button.id}`} aria-label={button.label}
            title={button.title} disabled={button.disabled} onClick={button.run}><Icon name={button.icon} /></button>)}
      </div>
      <div className="netlist-editor-filename">{state.info.fileName}{state.info.modified || state.body !== state.info.text ? " *" : ""}</div>
      <div className="netlist-source-and-results">
        <textarea key={state.info.generation} ref={textarea} aria-label="Netlist source" spellCheck={false} wrap="off" disabled={blocked} readOnly={state.info.readOnly}
          onCut={(event) => { event.preventDefault(); rememberSelection(event.currentTarget); controller.cut(); }}
          onCopy={(event) => { event.preventDefault(); rememberSelection(event.currentTarget); controller.copy(); }}
          onPaste={(event) => { event.preventDefault(); rememberSelection(event.currentTarget); controller.paste(); }}
          value={textareaText(state.body)} onSelect={(event) => rememberSelection(event.currentTarget)} onBeforeInput={(event) =>
          {
            const inputType = (event.nativeEvent as InputEvent).inputType ?? "";
            if (cutInput(inputType) || pasteInput(inputType)) { event.preventDefault(); pendingEditSelection.current = null; return; }
            const history = historyInput(inputType);
            if (history)
            {
              pendingEditSelection.current = null;
              if (event.nativeEvent.cancelable)
              {
                event.preventDefault();
                if (history === "undo" && !blocked) { controller.command({ type: "undo" }); }
              }
              return;
            }
            rememberSelection(event.currentTarget);
            pendingEditSelection.current = beforeEditSelection.current;
          }} onChange={(event) =>
          {
            const inputType = (event.nativeEvent as InputEvent).inputType ?? "";
            if (cutInput(inputType) || pasteInput(inputType)) { event.currentTarget.value = textareaText(controller.getSnapshot().body); pendingEditSelection.current = null; return; }
            const history = historyInput(inputType);
            if (history)
            {
              pendingEditSelection.current = null;
              event.currentTarget.value = textareaText(controller.getSnapshot().body);
              if (history === "undo" && !blocked) { controller.command({ type: "undo" }); }
              return;
            }
            const selection = pendingEditSelection.current ?? beforeEditSelection.current;
            pendingEditSelection.current = null;
            controller.edit(event.currentTarget.value, selection);
          }} />
        {!!state.findings?.length && <aside className="netlist-erc" aria-label="Electrical rules check">
          <header><h3>Electrical rules</h3>
            <button type="button" aria-label="Close electrical rules" onClick={() => controller.dismissFindings()}>×</button></header>
          <p>Flat netlist · Untyped pins use passive rules</p>
          <ol>{state.findings.map((item, index) => <li key={index}>
            <strong className={item.severity}>{item.severity}</strong>
            <span>{item.message}</span>
            <div>{item.targets.map(target =>
              <button type="button" key={target.start} disabled={blocked} onClick={() => controller.showFinding(target)}>
                Line {target.line}, col {target.column}
              </button>)}</div>
          </li>)}</ol>
        </aside>}
        {state.voltages && <NodalVoltages ac={state.ac} rows={state.voltages} close={() => controller.dismissVoltages()} />}
      </div>
      <section className="netlist-editor-messages" aria-label="Netlist messages" hidden={!state.info.warningsVisible || (!!state.findings?.length && !state.error)}>
        <h3>Messages</h3>
        {state.error ? <p className="dialog-error" role="alert">{state.error}</p> : <p>{state.findings?.length === 0 ? "No electrical rule violations in the flat netlist. Untyped pins use passive rules." : "No messages."}</p>}
      </section>
      <footer><span role="status">{state.busy ? "Applying editor changes…"
        : !state.error && !state.pendingEdits && state.findings ? ercSummary(state.findings)
        : !state.error && !state.pendingEdits && state.info.compilation?.success && (!state.info.compilation.voltages || state.voltages) && (!state.info.compilation.transfer || state.transfer) ? state.info.compilation.message
        : state.info.fileOutcome === "saved" ? `Saved ${state.info.fileName}`
        : state.info.fileOutcome === "opened" ? `Opened ${state.info.fileName}`
        : state.info.fileOutcome === "cancelled" ? "File operation cancelled."
        : state.info.search.outcome === "notFound" ? `Not found: ${state.info.search.options.query}`
        : state.info.search.outcome === "replaced" ? `Replaced ${state.info.search.replacementCount} match(es).`
        : state.info.search.outcome === "found" ? "Match selected in the netlist source." : "Netlist text is separate from the schematic."}</span></footer>
      {state.error && !state.info.warningsVisible && <p className="dialog-error" role="alert">{state.error}</p>}
      {!state.info.parameters && hasNetlistModal(state.info) && !state.busy && <button type="button" onClick={() => controller.finishModal()}>Return to Netlist Editor</button>}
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
