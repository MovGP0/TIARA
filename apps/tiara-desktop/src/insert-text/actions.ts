import { TextActionCommand as Command, TextActionSession } from "../wasm.ts";
import { textEntryError } from "./domain.ts";
import { selectedMemoText } from "./copy.ts";
import { prepareMemoPaste } from "./paste.ts";
import { prepareEquationSource } from "./files.ts";
import type { TextMemo } from "./memo.ts";
import type { EquationText, TextFormat } from "../formatted-text/types.ts";
import type { TextEntryRange, TextInsertionAction, TextInsertionInfo } from "./types.ts";

type ActionPort = (session: string, action: TextInsertionAction) => Promise<void>;
type HelpPort = (session: string) => Promise<void>;
type ReadPort = (session: string) => Promise<string | null>;
type WritePort = (session: string, text: string) => Promise<void>;
type PreviewPort = (session: string, body: string, format: TextFormat) => Promise<EquationText>;
type SelectPort = (range: TextEntryRange) => void;
type Callbacks = { busy(value: boolean): void; error(value: string): void; close(accepted: boolean): void };

function whole(body: string): TextEntryRange {
  return { start: 0, end: body.length, direction: "forward" };
}

function validate(body: string) {
  selectedMemoText(body, whole(body));
  const invalid = textEntryError(body);
  if (invalid) throw new Error(invalid);
}

/** Native, clipboard and memo bindings for the Rust text-entry controller. */
export class TextEntryActions {
  private readonly session: TextActionSession;
  private readonly action: ActionPort;
  private readonly showHelp: HelpPort;
  private readonly callbacks: Callbacks;

  constructor(info: TextInsertionInfo, action: ActionPort, showHelp: HelpPort, callbacks: Callbacks) {
    this.session = new TextActionSession(info.session, info.clipboardAvailable === true,
      info.fileDialogsAvailable === true, info.helpAvailable === true);
    this.action = action;
    this.showHelp = showHelp;
    this.callbacks = callbacks;
  }

  get busy() { return this.session.busy(); }
  get available() { return this.session.available(); }
  get canCopy() { return this.session.allows(Command.Copy); }
  get canPaste() { return this.session.allows(Command.Paste); }
  get canOpen() { return this.session.allows(Command.Open); }
  get canSaveFile() { return this.session.allows(Command.Save); }

  private run(command: Command, ports: object): Promise<void> {
    const { busy, close, error } = this.callbacks;
    return this.session.execute(command, { ...ports, busy, close, error: (reason: unknown) => error(String(reason)) });
  }

  saveAs(memo: Pick<TextMemo, "getSnapshot" | "assertUnchanged">,
    choose: (session: string, body: string) => Promise<string | null>, write: WritePort) {
    return this.run(Command.Save, { memo, choose, write, validate });
  }
  // The dialog always asks for a destination, including for Save.
  save = this.saveAs;

  openFile(memo: Pick<TextMemo, "getSnapshot" | "assertUnchanged" | "loadFile">,
    read: ReadPort, preview: PreviewPort, show: (content: EquationText) => void) {
    return this.run(Command.Open, { memo, read, preview, show, source: prepareEquationSource });
  }

  view(memo: Pick<TextMemo, "getSnapshot" | "assertCurrent" | "changeMode">,
    preview: PreviewPort, show: (content: EquationText) => void) {
    return this.run(Command.View, { memo, preview, show });
  }

  private insert(insert: () => boolean) { void this.run(Command.Insert, { insert }); }
  insertSymbol(memo: Pick<TextMemo, "insertSymbol">) { this.insert(() => memo.insertSymbol()); }
  insertFraction(memo: Pick<TextMemo, "insertFraction">) { this.insert(() => memo.insertFraction()); }
  insertExponent(memo: Pick<TextMemo, "insertExponent">) { this.insert(() => memo.insertExponent()); }
  insertIndex(memo: Pick<TextMemo, "insertIndex">) { this.insert(() => memo.insertIndex()); }
  insertSpecialCharacter(memo: Pick<TextMemo, "insertSpecialCharacter">) { this.insert(() => memo.insertSpecialCharacter()); }
  insertAnchor(memo: Pick<TextMemo, "insertAnchor">) { this.insert(() => memo.insertAnchor()); }

  selectAll(body: string, select: SelectPort) {
    if (this.available) select(whole(body));
  }
  async copyAll(body: string, select: SelectPort, write: WritePort) {
    if (!this.canCopy) return;
    const range = whole(body);
    select(range);
    await this.copy(body, range, write);
  }
  copy(body: string, range: TextEntryRange, write: WritePort) {
    return this.run(Command.Copy, { body, range, write, selected: selectedMemoText });
  }
  cut(memo: Pick<TextMemo, "getSnapshot" | "replace">, write: WritePort) {
    return this.run(Command.Cut, { memo, write, selected: selectedMemoText });
  }
  paste(memo: Pick<TextMemo, "getSnapshot" | "replace">, read: ReadPort) {
    return this.run(Command.Paste, { memo, read, replacement: prepareMemoPaste });
  }
  send(action: TextInsertionAction) {
    const submit = (session: string) => this.action(session, action);
    return action.type === "cancel" ? this.run(Command.Cancel, { submit })
      : this.run(Command.Accept, { submit, body: action.body, invalid: textEntryError });
  }
  help() { return this.run(Command.Help, { submit: this.showHelp }); }
}
