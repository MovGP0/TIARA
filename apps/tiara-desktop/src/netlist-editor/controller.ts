import { NetlistSession, type NetlistCommand } from "../wasm.ts";
import type { AnalysisParameterAction } from "../analysis-parameters/types.ts";
import { locateFindings, type LocatedFinding } from "./erc.ts";
import { netlistModal } from "./modal.ts";
import type { AcTransferSettings, DcTransferSettings, TemperatureSettings, TransientSettings } from "../analysis";
import type { AnalysisRequest, TransferReply, AcFrequency, NetlistModalKind, NetlistPrintRequest, NetlistPrinterSetupRequest } from "./types.ts";
import type { NetlistEditorAction, NetlistEditorCommand, NetlistEditorInfo, NetlistFindOptions, NetlistReplaceOptions, NetlistSelection, NetlistSelectionSource, NetlistVoltage } from "./types.ts";

type Port = (action: NetlistEditorAction) => Promise<NetlistEditorInfo | null>;
export const NETLIST_CLIPBOARD_IDLE_MS = 250;
interface State { findings: LocatedFinding[] | null; transfer: TransferReply | null; ac: AcFrequency | null; voltages: NetlistVoltage[] | null; info: NetlistEditorInfo; body: string; pendingEdits: number; busy: boolean; closed: boolean; exitRequested: boolean; error: string; restoredSelection: NetlistSelection | null; selected: NetlistSelectionSource | null; searchDraft: NetlistFindOptions; replaceDraft: NetlistReplaceOptions }

/** Serialize edits and commands; an older acknowledgement must not replace newer typing. */
export class NetlistEditorController
{
  private port: Port;
  private state: State;
  private listeners = new Set<() => void>();
  private tail: Promise<void> = Promise.resolve();
  private session: NetlistSession;

  constructor(info: NetlistEditorInfo, port: Port)
  {
    this.port = port;
    this.session = new NetlistSession(info);
    this.state = this.session.snapshot() as State;
  }

  // Never notify React during a mutable WASM call. A listener may synchronously
  // read editor capabilities or enqueue an operation against the new snapshot.
  private notify()
  {
    const next = this.session.snapshot() as State;
    if (this.state === next) { return; }
    this.state = next;
    for (const listener of this.listeners) { listener(); }
  }

  getSnapshot = (): State => this.state;
  subscribe = (listener: () => void): (() => void) =>
  {
    this.listeners.add(listener);
    return () => { this.listeners.delete(listener); };
  };
  select(selection: NetlistSelection) { this.session.select(selection); this.notify(); }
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
  get canSelectAll(): boolean { return this.session.ready(); }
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
  dismissTransfer() { this.session.dismiss_transfer(); this.notify(); }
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
  dismissVoltages() { this.session.dismiss_voltages(); this.notify(); }
  checkRules()
  {
    if (this.canSelectAll) { this.command({ type: "erc", text: this.state.body, generation: this.state.info.generation }); }
  }
  dismissFindings() { this.session.dismiss_findings(); this.notify(); }
  showFinding(target: LocatedFinding["targets"][number]) { this.session.show_finding(target); this.notify(); }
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
    this.command({ type: "beginParameters", source: this.session.caret("parameters") });
  }
  async finishParameters(request: string, action: AnalysisParameterAction)
  {
    const info = this.state.info;
    const message = this.session.start_parameters(request, action) as NetlistEditorAction;
    this.notify();
    try {
      this.session.parameters(info, await this.port(message), action.type === "cancel");
      this.notify();
    } finally { this.resume(); }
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
      this.session.drained();
      const reply = await this.port({ type: "change", session: info.session, revision: info.revision,
        command: { type: ({ options: "beginOptions", mode: "beginMode", printerSetup: "beginPrinterSetup", print: "beginPrint" } as const)[kind] } });
      const request = reply && netlistModal(reply, kind);
      this.session.modal_response(reply, true, request);
      this.notify();
      try
      {
        await open(reply!);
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
    this.session.modal_response(reply, false, null);
    this.notify();
  }
  private runModal(operation: () => Promise<void>)
  {
    this.session.start_modal();
    this.notify();
    this.tail = this.tail.then(operation).catch(reason => {
      this.session.modal_error(String(reason));
      this.notify();
    }).finally(() => {
      this.session.finish_modal();
      this.notify();
      this.continueExit();
    });
  }
  changeFindOptions(options: Partial<NetlistFindOptions>)
  {
    this.session.options(false, options);
    this.notify();
  }
  changeReplaceOptions(options: Partial<NetlistReplaceOptions>)
  {
    this.session.options(true, options);
    this.notify();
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
    const source = this.session.caret(action);
    this.notify();
    return source;
  }
  get canCopy(): boolean { return this.session.can_copy(); }
  get canPaste(): boolean { return this.session.editable() && this.state.info.pasteAvailable === true; }
  paste()
  {
    if (!this.session.editable()) { return; }
    const source = this.sourceAtCaret("pasting");
    // A user gesture rechecks the native clipboard even if the cached status is old.
    if (source) { this.command({ type: "paste", source }); }
  }
  async refreshClipboard()
  {
    const request = this.session.start_probe();
    if (!request) { return; }
    try { this.session.finish_probe(await this.port(request), false); }
    catch { this.session.finish_probe(null, true); }
    this.notify();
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
  edit(text: string, selection?: NetlistSelection)
  {
    this.enqueue(this.session.edit(text, selection), false);
  }
  command(command: NetlistEditorCommand)
  {
    this.enqueue(this.session.command(command), true);
  }
  requestExit()
  {
    this.session.request_exit();
    this.notify();
    this.continueExit();
  }
  private continueExit()
  {
    if (this.session.should_close()) { this.command({ type: "requestClose" }); }
  }
  private enqueue(job: NetlistCommand | undefined, control: boolean)
  {
    if (!job) { return; }
    this.notify();
    this.tail = this.tail.then(async () => {
      const action = this.session.action(job) as NetlistEditorAction;
      this.session.accept(job, await this.port(action), locateFindings);
      this.notify();
    }).catch(reason => {
      this.session.reject(job, String(reason));
      this.notify();
    }).finally(() => {
      this.session.finish(job);
      job.free();
      this.notify();
      if (!control) { return; }
      if (this.state.exitRequested) { this.continueExit(); }
      else if (!this.state.closed && !this.state.error && this.state.info.openReady) { this.command({ type: "readOpen" }); }
    });
  }
  async suspend()
  {
    this.session.suspend();
    this.notify();
    await this.tail;
    try { this.session.drained(); }
    catch (error) { this.resume(); throw error; }
  }
  resume() { this.session.resume(); this.notify(); this.continueExit(); }
}
