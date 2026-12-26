import type { AnalysisParameterAction } from "../analysis-parameters/types.ts";
import { locateFindings, type LocatedFinding } from "./erc.ts";
import { hasNetlistModal, netlistModal } from "./modal.ts";
import type { AcTransferSettings, DcTransferSettings, TemperatureSettings, TransientSettings } from "../analysis";
import type { AnalysisRequest, FrequencyResponse, TransferReply, AcFrequency, NetlistModalKind, NetlistPrintRequest, NetlistPrinterSetupRequest } from "./types.ts";
import type { NetlistEditorAction, NetlistEditorCommand, NetlistEditorInfo, NetlistFindOptions, NetlistReplaceOptions, NetlistSelection, NetlistSelectionSource, NetlistVoltage } from "./types.ts";

type Port = (action: NetlistEditorAction) => Promise<NetlistEditorInfo | null>;
export const NETLIST_CLIPBOARD_IDLE_MS = 250;
function validOmissions(rows: number[][], omitted: number[] | undefined)
{
  if (omitted === undefined) { return true; }
  if (!Array.isArray(omitted)) { return false; }
  let index = 0;
  let previous = -1;
  for (const time of omitted)
  {
    if (!Number.isFinite(time) || time < 0 || time <= previous) { return false; }
    while (index < rows.length && rows[index][0] < time) { index++; }
    if (rows[index]?.[0] === time) { return false; }
    previous = time;
  }
  return true;
}

function validResponse(data: FrequencyResponse, kind: "V" | "I", reference?: FrequencyResponse)
{
  const { columns, rows, plots } = data;
  if (columns.length < 3 || columns.length % 2 !== 1 || columns[0] !== "frequency" || !rows.length
    || new Set(columns).size !== columns.length || (reference && (reference.rows.length !== rows.length || reference.plots.length !== plots.length))) { return false; }
  for (let i = 1; i < columns.length; i += 2)
  {
    const name = columns[i];
    if (!name.startsWith(kind + "(") || name.length < 4 || !name.endsWith(")") || columns[i + 1] !== "P" + name.slice(1)) { return false; }
  }
  return rows.every((row, i) => row.length === columns.length && row[0] > 0 && (!i || row[0] > rows[i - 1][0])
    && (!reference || row[0] === reference.rows[i][0])
    && row.every((value, j) => Number.isFinite(value) && (j % 2 === 0 || value >= 0)))
    && plots.every((plot, i) => plot.title && plot.xLabel && plot.yLabel && (!reference || reference.plots[i].title === plot.title)
      && plot.curves.length * 2 + 1 === columns.length && plot.curves.every((curve, j) =>
        curve.name === columns[j * 2 + 1] && curve.points.length === rows.length
        && curve.points.every(point => point === null || (point.length === 2 && point.every(Number.isFinite)))));
}

interface State { findings: LocatedFinding[] | null; transfer: TransferReply | null; ac: AcFrequency | null; voltages: NetlistVoltage[] | null; info: NetlistEditorInfo; body: string; pendingEdits: number; busy: boolean; closed: boolean; exitRequested: boolean; error: string; restoredSelection: NetlistSelection | null; selected: NetlistSelectionSource | null; searchDraft: NetlistFindOptions; replaceDraft: NetlistReplaceOptions }

/** Serialize edits and commands; an older acknowledgement must not replace newer typing. */
export class NetlistEditorController
{
  private port: Port;
  private state: State;
  private listeners = new Set<() => void>();
  private tail: Promise<void> = Promise.resolve();
  private sequence = 0;
  private clipboardProbe = false;
  private modalRunning = false;

  constructor(info: NetlistEditorInfo, port: Port)
  {
    this.port = port;
    this.state = { findings: null, transfer: null, ac: null, voltages: null, info, body: info.text, pendingEdits: 0, busy: false, closed: false, exitRequested: false, error: "", restoredSelection: null, selected: null, searchDraft: { ...info.search.options }, replaceDraft: { ...info.search.replaceOptions } };
  }
  getSnapshot = (): State => this.state;
  subscribe = (listener: () => void): (() => void) =>
  {
    this.listeners.add(listener);
    return () => { this.listeners.delete(listener); };
  };
  select(selection: NetlistSelection)
  {
    if (this.state.busy || this.state.closed || this.state.info.pendingAction || this.state.info.openReady || this.modalPending) { return; }
    this.publish({ selected: { text: this.state.body, generation: this.state.info.generation, selection: { ...selection } } });
  }
  get canCut(): boolean
  {
    return !this.state.info.readOnly && this.canCopy;
  }
  get canDelete(): boolean { return this.canCut; }
  get canClose(): boolean
  {
    return this.canSelectAll;
  }
  close()
  {
    if (this.canClose)
    {
      this.command({ type: "requestClose" });
    }
  }
  get canSelectAll(): boolean
  {
    return !this.state.busy && !this.state.closed && !this.state.info.pendingAction && !this.state.info.openReady && !this.modalPending;
  }
  async analyze(request: AnalysisRequest, owner?: TransferReply): Promise<string>
  {
    if (!this.canSelectAll || (owner && this.state.transfer !== owner))
    {
      return "This analysis no longer belongs to the current source. Open it again.";
    }
    this.command({ type: "analyze", text: this.state.body, generation: this.state.info.generation, request });
    await this.tail;
    return this.state.error;
  }
  noise()
  {
    this.command({ type: "noise", text: this.state.body, generation: this.state.info.generation });
  }
  async transient(settings?: TransientSettings): Promise<string | null>
  {
    if (!this.canSelectAll || (settings && this.state.transfer?.type !== "transientSettings"))
    { return "The transient setup has expired. Open Transient Analysis again."; }
    this.command({ type: "transient", text: this.state.body, generation: this.state.info.generation, ...(settings ? { settings } : {}) });
    await this.tail;
    return this.state.error || null;
  }
  async acTransfer(settings?: AcTransferSettings): Promise<string | null>
  {
    if (!this.canSelectAll || (settings && this.state.transfer?.type !== "acSettings"))
    { return "The sweep setup has expired. Open AC Transfer Characteristic again."; }
    this.command({ type: "acTransfer", text: this.state.body, generation: this.state.info.generation, ...(settings ? { settings } : {}) });
    await this.tail;
    return this.state.error || null;
  }
  async temperature(settings?: TemperatureSettings): Promise<string | null>
  {
    if (!this.canSelectAll || (settings && this.state.transfer?.type !== "temperatureSettings"))
    { return "The temperature setup has expired. Open Temperature Analysis again."; }
    this.command({ type: "temperature", text: this.state.body, generation: this.state.info.generation, ...(settings ? { settings } : {}) });
    await this.tail;
    return this.state.error || null;
  }
  async dcTransfer(settings?: DcTransferSettings): Promise<string | null>
  {
    if (!this.canSelectAll || (settings && this.state.transfer?.type !== "settings"))
    { return "The sweep setup has expired. Open DC Transfer Characteristic again."; }
    this.command({ type: "dcTransfer", text: this.state.body, generation: this.state.info.generation, ...(settings ? { settings } : {}) });
    await this.tail;
    return this.state.error || null;
  }
  dismissTransfer() { this.publish({ transfer: null }); }
  calculateDcVoltages()
  {
    if (this.canSelectAll) { this.command({ type: "dcNodalVoltages", text: this.state.body, generation: this.state.info.generation }); }
  }
  async calculateAcVoltages(frequency: string): Promise<string | null>
  {
    if (!this.canSelectAll) { return "Finish the current editor operation first."; }
    this.command({ type: "acNodalVoltages", frequency, text: this.state.body, generation: this.state.info.generation });
    await this.tail;
    // A native input rejection leaves the frequency dialog open. Compilation
    // and solver errors belong to the editor so it can select the bad card.
    return this.state.error && this.state.info.compilation?.message !== this.state.error ? this.state.error : null;
  }
  dismissVoltages() { this.publish({ voltages: null, ac: null }); }
  checkRules()
  {
    if (this.canSelectAll) { this.command({ type: "erc", text: this.state.body, generation: this.state.info.generation }); }
  }
  dismissFindings() { this.publish({ findings: null }); }
  showFinding(target: LocatedFinding["targets"][number])
  {
    if (!this.canSelectAll || this.state.pendingEdits || this.state.body !== this.state.info.text
      || !this.state.findings?.some(row => row.targets.includes(target))) { return; }
    const selection = { start: target.start, end: target.end };
    this.publish({ restoredSelection: selection, selected: { text: this.state.body, generation: this.state.info.generation, selection } });
  }
  compile()
  {
    if (this.canSelectAll) { this.command({ type: "compile", text: this.state.body, generation: this.state.info.generation }); }
  }
  selectAll()
  {
    if (this.canSelectAll) { this.command({ type: "selectAll", text: this.state.body, generation: this.state.info.generation }); }
  }
  get canHelp(): boolean { return this.canSelectAll && this.state.info.helpAvailable === true; }
  toggleWarnings()
  {
    if (this.canSelectAll)
    {
      this.command({ type: "toggleWarnings" });
    }
  }
  help() { if (this.canHelp) { this.command({ type: "help" }); } }
  openParameters()
  {
    if (!this.canSelectAll || this.state.info.readOnly) { return; }
    const { selected, info, body } = this.state;
    const selection = body === info.text ? info.selection : { start: 0, end: 0 };
    this.command({ type: "beginParameters", source: selected ?? { text: body, generation: info.generation, selection } });
  }
  async finishParameters(request: string, action: AnalysisParameterAction)
  {
    const { info, busy, closed } = this.state;
    if (busy || closed || !request || info.parameters?.session !== request)
    { throw new Error("This Set Parameters request has expired."); }
    this.publish({ busy: true });
    try
    {
      const reply = await this.port({ type: "finishParameters", session: info.session, revision: info.revision,
        generation: info.generation, request, action });
      if (!reply || hasNetlistModal(reply) || reply.session !== info.session || reply.revision !== info.revision + 1
        || reply.generation !== info.generation || reply.fileName !== info.fileName || this.state.info !== info
        || (action.type === "cancel" && reply.text !== info.text))
      { throw new Error("The Set Parameters result does not belong to this editor revision."); }
      this.publish({ info: reply, body: reply.text, restoredSelection: reply.selection, error: "",
        selected: { text: reply.text, generation: reply.generation, selection: reply.selection } });
    }
    finally { this.publish({ busy: false }); this.continueExit(); }
  }
  openOptions(open: () => Promise<void>)
  {
    this.openModal("options", open);
  }
  openMode(open: () => Promise<void>)
  {
    this.openModal("mode", open);
  }
  get canPrinterSetup(): boolean
  {
    return this.canSelectAll && this.state.info.printerSetupAvailable === true;
  }
  openPrinterSetup(open: (request: NetlistPrinterSetupRequest) => Promise<void>)
  {
    if (!this.canPrinterSetup)
    {
      return;
    }
    this.openModal("printerSetup", (info) =>
    {
      const modal = netlistModal(info, "printerSetup")!;
      return open({ session: info.session, revision: info.revision, generation: modal.generation, request: modal.request });
    });
  }
  private get modalPending(): boolean
  {
    return hasNetlistModal(this.state.info);
  }
  get canPrint(): boolean
  {
    return this.canSelectAll && this.state.info.printAvailable === true;
  }
  openPrint(open: (request: NetlistPrintRequest) => Promise<void>)
  {
    if (!this.canPrint)
    {
      return;
    }
    this.openModal("print", (info) =>
    {
      const modal = netlistModal(info, "print")!;
      return open({ session: info.session, revision: info.revision, generation: modal.generation, request: modal.request });
    });
  }
  private openModal(kind: NetlistModalKind, open: (info: NetlistEditorInfo) => Promise<void>)
  {
    if (!this.canSelectAll)
    {
      return;
    }
    this.runModal(async () =>
    {
      const info = this.state.info;
      if (this.state.body !== info.text)
      {
        throw new Error("Some netlist edits could not be applied. Keep the editor open and retry.");
      }
      const reply = await this.port({ type: "change", session: info.session, revision: info.revision,
        command: { type: ({ options: "beginOptions", mode: "beginMode", printerSetup: "beginPrinterSetup", print: "beginPrint" } as const)[kind] } });
      const request = reply && netlistModal(reply, kind);
      if (!reply || !request || request.generation !== info.generation || reply.session !== info.session
        || reply.generation !== info.generation || reply.text !== this.state.body || reply.revision <= info.revision)
      {
        throw new Error("The Netlist Editor dialog reservation did not open for the current source.");
      }
      this.publish({ info: reply });
      try
      {
        await open(reply);
      }
      finally
      {
        await this.releaseModal(kind);
      }
    });
  }
  finishOptions()
  {
    if (netlistModal(this.state.info, "options"))
    {
      this.finishModal();
    }
  }
  finishModal()
  {
    const request = netlistModal(this.state.info);
    if (!this.state.busy && !this.state.closed && request)
    {
      this.runModal(() => this.releaseModal(request.kind));
    }
  }
  private async releaseModal(kind: NetlistModalKind)
  {
    const info = this.state.info;
    const request = netlistModal(info, kind);
    if (!request)
    {
      throw new Error("The Netlist Editor dialog request is closed.");
    }
    const action: NetlistEditorAction = kind === "options"
      ? { type: "finishOptions", session: info.session, revision: info.revision, request: request.request }
      : { type: "finishModal", session: info.session, revision: info.revision, kind, generation: request.generation, request: request.request };
    const reply = await this.port(action);
    if (!reply || hasNetlistModal(reply) || reply.session !== info.session || reply.generation !== info.generation
      || reply.text !== this.state.body || reply.revision <= info.revision)
    {
      throw new Error("The Netlist Editor dialog completion is no longer current.");
    }
    this.publish({ info: reply });
  }
  private runModal(operation: () => Promise<void>)
  {
    this.modalRunning = true;
    this.publish({ busy: true, error: "", restoredSelection: null });
    this.tail = this.tail.then(operation).catch((reason) => this.publish({ error: String(reason), exitRequested: false }))
      .finally(() =>
      {
        this.modalRunning = false;
        this.publish({ busy: false, restoredSelection: this.state.selected?.selection ?? null });
        this.continueExit();
      });
  }
  changeFindOptions(options: Partial<NetlistFindOptions>)
  {
    if (this.canSelectAll) { this.publish({ searchDraft: { ...this.state.searchDraft, ...options } }); }
  }
  changeReplaceOptions(options: Partial<NetlistReplaceOptions>)
  {
    if (this.canSelectAll) { this.publish({ replaceDraft: { ...this.state.replaceDraft, ...options } }); }
  }
  get canReplace(): boolean { return this.canSelectAll && !this.state.info.readOnly && this.state.info.search.replaceOpen; }
  replace(mode: "one" | "all")
  {
    if (!this.canReplace) { return; }
    const source = this.sourceAtCaret("replacing");
    if (source) { this.command({ type: "replace", source, options: { ...this.state.replaceDraft }, mode }); }
  }
  get canSearchAgain(): boolean { return this.canSelectAll && this.state.info.search.againEnabled; }
  searchAgain()
  {
    if (!this.canSearchAgain) { return; }
    const source = this.sourceAtCaret("searching");
    if (source) { this.command({ type: "searchAgain", source }); }
  }
  find()
  {
    if (!this.canSelectAll || (!this.state.info.search.open && !this.state.info.search.replaceOpen)) { return; }
    const source = this.sourceAtCaret("searching");
    if (!source) { return; }
    this.command(this.state.info.search.replaceOpen ? { type: "findReplacement", source, options: { ...this.state.replaceDraft } }
      : { type: "find", source, options: { ...this.state.searchDraft } });
  }
  private sourceAtCaret(action: "pasting" | "searching" | "replacing"): NetlistSelectionSource | null
  {
    if (this.state.selected) { return this.state.selected; }
    if (this.state.pendingEdits > 0 || this.state.body !== this.state.info.text)
    {
      this.publish({ error: `Set the netlist caret before ${action}.` }); return null;
    }
    return { text: this.state.body, generation: this.state.info.generation, selection: { ...this.state.info.selection } };
  }
  get canCopy(): boolean
  {
    const { selected, info, body, busy, closed } = this.state;
    return !busy && !closed && !info.pendingAction && !info.openReady && !hasNetlistModal(info) && selected !== null
      && selected.text === body && selected.generation === info.generation && selected.selection.start < selected.selection.end;
  }
  private get editable(): boolean
  {
    return this.canSelectAll && !this.state.info.readOnly;
  }
  get canPaste(): boolean { return this.editable && this.state.info.pasteAvailable === true; }
  paste()
  {
    if (!this.editable) { return; }
    const source = this.sourceAtCaret("pasting");
    // A direct user gesture rechecks the native clipboard even if an idle
    // availability snapshot is old. The menu uses canPaste for its state.
    if (source) { this.command({ type: "paste", source }); }
  }
  private get clipboardIdle(): boolean
  {
    return !this.state.busy && !this.state.closed && this.state.pendingEdits === 0 && this.state.body === this.state.info.text
      && !this.state.info.pendingAction && !this.state.info.openReady && !this.modalPending;
  }
  async refreshClipboard()
  {
    if (this.clipboardProbe || !this.clipboardIdle) { return; }
    this.clipboardProbe = true;
    const stamp = this.state.info;
    const current = () => this.clipboardIdle && this.state.info.session === stamp.session && this.state.info.revision === stamp.revision
      && this.state.info.generation === stamp.generation;
    try
    {
      const reply = await this.port({ type: "clipboardStatus", session: stamp.session, revision: stamp.revision });
      if (reply && current() && reply.session === stamp.session && reply.revision === stamp.revision && reply.generation === stamp.generation && reply.text === stamp.text)
      {
        this.publish({ info: { ...this.state.info, pasteAvailable: reply.pasteAvailable } });
      }
    }
    catch { if (current()) { this.publish({ info: { ...this.state.info, pasteAvailable: null } }); } }
    finally { this.clipboardProbe = false; }
  }
  cut()
  {
    if (this.canCut && this.state.selected) { this.command({ type: "cut", source: this.state.selected }); }
  }
  copy()
  {
    if (this.canCopy && this.state.selected) { this.command({ type: "copy", source: this.state.selected }); }
  }
  deleteSelection()
  {
    if (this.canDelete && this.state.selected) { this.command({ type: "delete", source: this.state.selected }); }
  }
  private publish(change: Partial<State>)
  {
    const previous = this.state.info;
    const next = change.info;
    if (change.closed || (change.body !== undefined && change.body !== this.state.body)
      || (next && (previous.session !== next.session || previous.generation !== next.generation
        || previous.fileName !== next.fileName || previous.text !== next.text)))
    {
      change.findings = null;
      change.transfer = null;
      change.voltages = null;
      change.ac = null;
    }
    this.state = { ...this.state, ...change };
    for (const listener of this.listeners) { listener(); }
  }
  edit(text: string, selection?: NetlistSelection)
  {
    if (this.state.busy || this.state.closed || this.state.info.readOnly || this.state.info.pendingAction || this.state.info.openReady || this.modalPending) { return; }
    this.publish({ body: text, pendingEdits: this.state.pendingEdits + 1, error: "", restoredSelection: null, selected: null });
    this.enqueue({ type: "text", text, ...(selection ? { selection } : {}) }, false);
  }
  command(command: NetlistEditorCommand)
  {
    if (this.state.busy || this.state.closed || this.modalPending) { return; }
    if (command.type === "beginParameters" && (!this.canSelectAll || this.state.info.readOnly)) { return; }
    if (command.type === "help" && !this.canHelp) { return; }
    if ((command.type === "beginMode" || command.type === "beginOptions") && !this.canSelectAll) { return; }
    if (command.type === "beginPrinterSetup" && !this.canPrinterSetup)
    {
      return;
    }
    if (command.type === "beginPrint" && !this.canPrint)
    {
      return;
    }
    if (command.type === "toggleWarnings" && !this.canSelectAll) { return; }
    if (command.type === "undo" && (this.state.info.pendingAction || this.state.info.openReady
      || (!this.state.info.canUndo && this.state.pendingEdits === 0 && this.state.body === this.state.info.text))) { return; }
    if ((command.type === "selectAll" || command.type === "analyze" || command.type === "noise" || command.type === "erc" || command.type === "compile" || command.type === "transient" || command.type === "acTransfer" || command.type === "dcTransfer" || command.type === "temperature" || command.type === "dcNodalVoltages" || command.type === "acNodalVoltages") && !this.canSelectAll) { return; }
    if ((command.type === "openFind" || command.type === "openReplace" || command.type === "closeFind" || command.type === "find" || command.type === "findReplacement") && !this.canSelectAll) { return; }
    if (command.type === "find" && !this.state.info.search.open) { return; }
    if (command.type === "findReplacement" && !this.state.info.search.replaceOpen) { return; }
    if (command.type === "replace" && !this.canReplace) { return; }
    if (command.type === "searchAgain" && !this.canSearchAgain) { return; }
    if ((command.type === "cut" || command.type === "copy" || command.type === "paste" || command.type === "delete") && (this.state.info.pendingAction || this.state.info.openReady || (command.type !== "copy" && this.state.info.readOnly)
      || (command.type !== "paste" && command.source.selection.start === command.source.selection.end))) { return; }
    const configured = command.type === "temperature" || command.type === "dcTransfer" || command.type === "acTransfer" || command.type === "transient";
    this.publish({ busy: true, error: "", restoredSelection: null,
      ...(command.type === "analyze" || command.type === "noise" || command.type === "erc" || command.type === "compile" || command.type === "dcNodalVoltages" || command.type === "acNodalVoltages" || configured
        ? { findings: null, voltages: null, ac: null, transfer: command.type === "analyze" || (configured && command.settings) ? this.state.transfer : null } : {}) });
    this.enqueue(command, true);
  }
  requestExit()
  {
    if (this.state.closed) { return; }
    this.publish({ exitRequested: true, error: "" });
    this.continueExit();
  }
  private continueExit()
  {
    if (this.state.exitRequested && !this.state.busy && !this.state.closed && !this.state.error && !this.modalPending && this.state.info.pendingAction !== "close")
    {
      this.command({ type: "requestClose" });
    }
  }
  private enqueue(command: NetlistEditorCommand, control: boolean)
  {
    const sequence = ++this.sequence;
    const analysis = command.type === "dcNodalVoltages" || command.type === "acNodalVoltages";
    const mode = command.type === "analyze" ? "analysis" : command.type === "acNodalVoltages" ? "AC" : "DC";
    const sweep = command.type === "analyze" || command.type === "noise" || command.type === "temperature" || command.type === "dcTransfer" || command.type === "acTransfer" || command.type === "transient";
    const validatesSource = analysis || sweep || command.type === "compile" || command.type === "erc";
    const keepsSelection = validatesSource || command.type === "help" || command.type === "toggleWarnings";
    const preservedSource = keepsSelection ? this.state.selected : null;
    const fileCommand = command.type === "saveAs" || command.type === "save" || command.type === "readOpen";
    this.tail = this.tail.then(async () =>
    {
      const info = this.state.info;
      if (control && this.state.body !== info.text) { throw new Error("Some netlist edits could not be applied. Keep the editor open and retry."); }
      if ("source" in command && (command.source.text !== info.text || command.source.generation !== info.generation))
      {
        throw new Error("This netlist selection is no longer current. Select the source again.");
      }
      if ((command.type === "selectAll" || validatesSource) && (command.text !== info.text || command.generation !== info.generation))
      {
        throw new Error("This netlist source is no longer current. Select the source again.");
      }
      const reply = await this.port({ type: "change", session: info.session, revision: info.revision, command });
      if (command.type === "beginParameters" && (!reply?.parameters?.session || reply.parameters.rows?.length !== 45
        || reply.fileName !== info.fileName || reply.session !== info.session || reply.revision !== info.revision + 1
        || reply.text !== info.text || reply.generation !== info.generation || sequence !== this.sequence))
      { throw new Error("The Set Parameters dialog does not belong to this editor revision."); }
      if (validatesSource && (!reply?.compilation || reply.fileName !== info.fileName || reply.session !== info.session || reply.revision !== info.revision + 1
        || reply.text !== command.text || reply.generation !== command.generation || sequence !== this.sequence))
      {
        throw new Error(command.type === "erc" ? "The ERC result does not belong to this editor revision." : analysis || sweep ? "The " + mode + " result does not belong to this editor revision." : "The compile result does not belong to this editor revision.");
      }
      if (reply === null) { this.publish({ closed: true }); }
      else
      {
        const failed = validatesSource && reply.compilation?.success === false;
        const voltages = reply.compilation?.voltages;
        const ac = reply.compilation?.ac;
        const transfer = reply.compilation?.transfer;
        let findings: LocatedFinding[] | null = null;
        if (command.type === "erc" && !failed)
        {
          if (transfer || voltages || ac || !reply.compilation?.success || !reply.compilation.message)
          { throw new Error("The ERC result is incomplete."); }
          findings = locateFindings(reply.text, reply.compilation.findings);
        }
        if (command.type === "analyze" && !failed)
        {
          if (!reply.compilation?.success || voltages || ac || transfer?.type !== command.request.family
            || transfer.data?.kind !== command.request.settings.kind)
          { throw new Error("The result does not match the selected analysis."); }
        }
        if (command.type === "transient" && !failed)
        {
          if (!transfer || voltages || ac || (transfer.type === "transientSettings" ? command.settings
            : transfer.type !== "transientResults" || !validOmissions(transfer.rows, transfer.omitted) || transfer.columns[0] !== "time" || transfer.columns.length < 2
              || transfer.columns.slice(1).some(name => !/^(?:Excitation )?[VI]\(.+\)$/.test(name))
              || new Set(transfer.columns).size !== transfer.columns.length || !transfer.rows.length
              || transfer.rows.some((row, i) => row.length !== transfer.columns.length || row.some(value => !Number.isFinite(value))
                || row[0] < 0 || (i > 0 && row[0] <= transfer.rows[i - 1][0]))))
          {
            throw new Error("The transient result is incomplete.");
          }
        }
        if (command.type === "noise" && !failed)
        {
          if (transfer?.type !== "noiseResults" || voltages || ac || !transfer.probe || !transfer.source
            || transfer.columns.length < 5 || !transfer.rows.length || transfer.columns.some(name => !name)
            || transfer.rows.some((row, i) => row.length !== transfer.columns.length || row[0] <= 0
              || (i > 0 && row[0] <= transfer.rows[i - 1][0]) || (row[2] === null) !== (row[4] === 0)
              || row.some((value, j) => value === null ? j !== 2 : !Number.isFinite(value) || value < 0)))
          {
            throw new Error("The noise analysis result is incomplete.");
          }
        }
        if (command.type === "acTransfer" && !failed)
        {
          if (!transfer || voltages || ac || (transfer.type === "acSettings" ? command.settings
            : transfer.type !== "acResults" || !validResponse(transfer.voltage, "V")
              || (transfer.current && !validResponse(transfer.current, "I", transfer.voltage))))
          {
            throw new Error("The AC sweep response is incomplete.");
          }
        }
        if (command.type === "temperature" && !failed)
        {
          if (!transfer || voltages || ac || (transfer.type === "temperatureSettings" ? command.settings
            : transfer.type !== "temperatureResults" || transfer.columns[0] !== "TEMP" || transfer.columns.length < 2
              || transfer.columns.slice(1).some(name => !/^[VI]\(.+\)(?: \[.+\])?$/.test(name))
              || new Set(transfer.columns).size !== transfer.columns.length || !transfer.rows.length
              || (command.settings && transfer.rows.length !== Number(command.settings.points))
              || transfer.rows.some((row, i) => row.length !== transfer.columns.length || row.some(value => !Number.isFinite(value))
                || row[0] <= -273.15 || (command.settings && i > 0 && row[0] <= transfer.rows[i - 1][0]))))
          {
            throw new Error("The temperature sweep response is incomplete.");
          }
        }
        if (command.type === "dcTransfer" && !failed)
        {
          if (!transfer || voltages || ac || (transfer.type === "settings"
            ? command.settings || !transfer.sources.length || transfer.sources.some(name => !/^(?:[IVR]|TEMP$)/i.test(name))
            : transfer.type !== "results" || transfer.columns.length < 2 || !transfer.rows.length
              || transfer.columns.some(name => !name) || new Set(transfer.columns).size !== transfer.columns.length
              || transfer.rows.some(row => row.length !== transfer.columns.length || row.some(value => !Number.isFinite(value)))))
          {
            throw new Error("The DC sweep response is incomplete.");
          }
        }
        if (analysis && !failed)
        {
          const invalidMode = command.type === "acNodalVoltages"
            ? !ac || ac.input !== command.frequency || !Number.isFinite(ac.hertz) || ac.hertz <= 0
            : ac !== undefined;
          if (invalidMode || !voltages?.length || voltages.some(row => !row.node || !Number.isFinite(row.volts)
            || (ac ? row.volts < 0 || !Number.isFinite(row.phaseDegrees) : row.phaseDegrees !== undefined)))
          {
            throw new Error("The " + mode + " solution is incomplete.");
          }
        }
        const range = failed ? reply.selection : keepsSelection ? preservedSource?.text === reply.text && preservedSource.generation === reply.generation ? preservedSource.selection : null
          : command.type === "copy" || (command.type === "paste" && reply.pasteAvailable === false) || (command.type === "searchAgain" && reply.search.outcome === null) ? command.source.selection
          : command.type === "undo" || command.type === "cut" || command.type === "paste" || command.type === "delete" || command.type === "selectAll" || command.type === "find" || command.type === "searchAgain" || command.type === "findReplacement" || command.type === "replace" ? reply.selection : null;
        const selected = this.state.selected;
        this.publish({ info: reply, ...(findings ? { findings } : {}), ...(sweep && !failed ? { transfer } : command.type === "analyze" ? { transfer: null } : {}), ...(analysis ? { voltages: failed ? null : voltages, ac: failed ? null : ac ?? null } : {}), ...(sequence === this.sequence ? { body: reply.text,
          selected: range ? { text: reply.text, generation: reply.generation, selection: range }
            : selected?.text === reply.text && selected.generation === reply.generation ? selected : null } : {}),
          ...(range && sequence === this.sequence ? { restoredSelection: range } : {}),
          error: failed ? reply.compilation!.message : reply.fileError ?? "",
          ...(command.type === "cancelQuestion" || (fileCommand && (reply.fileOutcome === "cancelled" || reply.fileOutcome === "failed")) ? { exitRequested: false } : {}) });
      }
    }).catch((reason) =>
    {
      this.publish({ error: String(reason), exitRequested: false,
        ...(command.type === "analyze" ? { transfer: null } : {}),
        ...(preservedSource?.text === this.state.body && preservedSource.generation === this.state.info.generation ? { restoredSelection: preservedSource.selection } : {}),
        ...("source" in command && command.source.text === this.state.body && command.source.generation === this.state.info.generation
          ? { restoredSelection: command.source.selection } : {}) });
    })
      .finally(() =>
      {
        if (!control) { this.publish({ pendingEdits: this.state.pendingEdits - 1 }); }
        if (control) { this.publish({ busy: false }); }
        if (control)
        {
          if (this.state.exitRequested) { this.continueExit(); }
          else if (!this.state.closed && !this.state.error && this.state.info.openReady) { this.command({ type: "readOpen" }); }
        }
      });
  }
  /** Stop new input and drain acknowledged edits before a replacement session opens. */
  async suspend()
  {
    if (this.state.busy || this.state.closed || this.modalPending) { throw new Error("Finish the current Netlist Editor command first."); }
    this.publish({ busy: true, restoredSelection: null });
    await this.tail;
    if (this.state.body !== this.state.info.text)
    {
      this.resume();
      throw new Error("Some netlist edits could not be applied. Keep the editor open and retry.");
    }
  }
  resume() { if (!this.state.closed && !this.modalRunning) { this.publish({ busy: false }); this.continueExit(); } }
}
