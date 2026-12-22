import { textEntryError } from "./domain.ts";
import { selectedMemoText } from "./copy.ts";
import { prepareMemoPaste } from "./paste.ts";
import { prepareEquationSource } from "./files.ts";
import type { TextMemo } from "./memo.ts";
import type { EquationText, TextFormat } from "../formatted-text/types.ts";
import type { TextEntryRange, TextInsertionAction, TextInsertionInfo } from "./types.ts";

type ActionPort = (session: string, action: TextInsertionAction) => Promise<void>;
type HelpPort = (session: string) => Promise<void>;
interface Callbacks
{
  busy: (value: boolean) => void;
  error: (value: string) => void;
  close: (accepted: boolean) => void;
}

/** Serialize source submission and non-closing Help without owning the draft. */
export class TextEntryActions
{
  private info: TextInsertionInfo;
  private action: ActionPort;
  private showHelp: HelpPort;
  private callbacks: Callbacks;
  private running = false;
  private closed = false;

  constructor(info: TextInsertionInfo, action: ActionPort, showHelp: HelpPort, callbacks: Callbacks)
  {
    this.info = info;
    this.action = action;
    this.showHelp = showHelp;
    this.callbacks = callbacks;
  }
  get busy(): boolean
  {
    return this.running;
  }
  get available(): boolean
  {
    return !this.running && !this.closed;
  }
  get canCopy(): boolean
  {
    return this.available && this.info.clipboardAvailable === true;
  }
  get canPaste(): boolean
  {
    return this.available && this.info.clipboardAvailable === true;
  }
  get canOpen(): boolean
  {
    return this.available && this.info.fileDialogsAvailable === true;
  }
  get canSaveFile(): boolean
  {
    return this.available && this.info.fileDialogsAvailable === true;
  }
  /** SaveMnuClick delegates to SaveAsMnuClick without an in-place-save branch. */
  save(memo: Pick<TextMemo, "getSnapshot" | "assertUnchanged">,
    choose: (session: string, body: string) => Promise<string | null>,
    write: (session: string, handle: string) => Promise<void>): Promise<void>
  {
    return this.saveAs(memo, choose, write);
  }
  async saveAs(memo: Pick<TextMemo, "getSnapshot" | "assertUnchanged">,
    choose: (session: string, body: string) => Promise<string | null>,
    write: (session: string, handle: string) => Promise<void>): Promise<void>
  {
    if (!this.canSaveFile)
    {
      return;
    }
    const captured = memo.getSnapshot();
    this.start();
    try
    {
      selectedMemoText(captured.body, { start: 0, end: captured.body.length, direction: "forward" });
      const invalid = textEntryError(captured.body);
      if (invalid)
      {
        throw new Error(invalid);
      }
      const handle = await choose(this.info.session, captured.body);
      if (handle !== null)
      {
        memo.assertUnchanged(captured);
        await write(this.info.session, handle);
      }
    }
    catch (reason)
    {
      this.callbacks.error(String(reason));
    }
    finally
    {
      this.finish();
    }
  }
  async openFile(memo: Pick<TextMemo, "getSnapshot" | "assertUnchanged" | "loadFile">,
    read: (session: string) => Promise<string | null>,
    preview: (session: string, body: string, format: TextFormat) => Promise<EquationText>,
    show: (content: EquationText) => void): Promise<void>
  {
    if (!this.canOpen)
    {
      return;
    }
    const captured = memo.getSnapshot();
    this.start();
    try
    {
      const selected = await read(this.info.session);
      if (selected === null)
      {
        return;
      }
      const body = prepareEquationSource(selected);
      memo.assertUnchanged(captured);
      if (captured.mode === "Edit")
      {
        memo.loadFile(captured, body);
        return;
      }
      let content: EquationText;
      try
      {
        content = await preview(this.info.session, body, "Tina");
      }
      catch (reason)
      {
        // A current but invalid source stays editable. Stale entries cannot apply it.
        await preview(this.info.session, body, "Plain");
        memo.loadFile(captured, body, "Edit");
        throw reason;
      }
      memo.loadFile(captured, body);
      show(content);
    }
    catch (reason)
    {
      this.callbacks.error(String(reason));
    }
    finally
    {
      this.finish();
    }
  }
  insertSymbol(memo: Pick<TextMemo, "insertSymbol">): void
  {
    this.insert(() => memo.insertSymbol());
  }
  insertFraction(memo: Pick<TextMemo, "insertFraction">): void
  {
    this.insert(() => memo.insertFraction());
  }
  insertExponent(memo: Pick<TextMemo, "insertExponent">): void
  {
    this.insert(() => memo.insertExponent());
  }
  insertIndex(memo: Pick<TextMemo, "insertIndex">): void
  {
    this.insert(() => memo.insertIndex());
  }
  insertSpecialCharacter(memo: Pick<TextMemo, "insertSpecialCharacter">): void
  {
    this.insert(() => memo.insertSpecialCharacter());
  }
  insertAnchor(memo: Pick<TextMemo, "insertAnchor">): void
  {
    this.insert(() => memo.insertAnchor());
  }
  private insert(run: () => boolean): void
  {
    if (!this.available)
    {
      return;
    }
    try
    {
      if (run())
      {
        this.callbacks.error("");
      }
    }
    catch (reason)
    {
      this.callbacks.error(String(reason));
    }
  }
  async view(memo: Pick<TextMemo, "getSnapshot" | "assertCurrent" | "changeMode">,
    parse: (session: string, body: string, format: TextFormat) => Promise<EquationText>, show: (content: EquationText) => void): Promise<void>
  {
    if (!this.available)
    {
      return;
    }
    const captured = memo.getSnapshot();
    if (captured.mode === "View")
    {
      return;
    }
    this.start();
    try
    {
      const content = await parse(this.info.session, captured.body, captured.textFormat);
      memo.assertCurrent(captured);
      show(content);
      memo.changeMode("View");
    }
    catch (reason)
    {
      this.callbacks.error(String(reason));
    }
    finally
    {
      this.finish();
    }
  }
  /** TDCopyBtn selects the entire source before copying and keeps that range. */
  async copyAll(body: string, select: (range: TextEntryRange) => void, write: (session: string, text: string) => Promise<void>): Promise<void>
  {
    if (!this.canCopy)
    {
      return;
    }
    const range: TextEntryRange = { start: 0, end: body.length, direction: "forward" };
    select(range);
    await this.copy(body, range, write);
  }
  async copy(body: string, range: TextEntryRange, write: (session: string, text: string) => Promise<void>): Promise<void>
  {
    if (!this.canCopy)
    {
      return;
    }
    let selected: string;
    try
    {
      selected = selectedMemoText(body, range);
    }
    catch (reason)
    {
      this.callbacks.error(String(reason));
      return;
    }
    if (!selected)
    {
      return;
    }
    this.start();
    try
    {
      await write(this.info.session, selected);
    }
    catch (reason)
    {
      this.callbacks.error(String(reason));
    }
    finally
    {
      this.finish();
    }
  }
  async cut(memo: Pick<TextMemo, "getSnapshot" | "replace">, write: (session: string, text: string) => Promise<void>): Promise<void>
  {
    if (!this.canCopy)
    {
      return;
    }
    const captured = memo.getSnapshot();
    if (captured.mode !== "Edit")
    {
      return;
    }
    let selected: string;
    try
    {
      selected = selectedMemoText(captured.body, captured.range);
    }
    catch (reason)
    {
      this.callbacks.error(String(reason));
      return;
    }
    if (!selected)
    {
      return;
    }
    this.start();
    try
    {
      await write(this.info.session, selected);
      memo.replace(captured, "");
    }
    catch (reason)
    {
      this.callbacks.error(String(reason));
    }
    finally
    {
      this.finish();
    }
  }
  async paste(memo: Pick<TextMemo, "getSnapshot" | "replace">, read: (session: string) => Promise<string | null>): Promise<void>
  {
    if (!this.canPaste)
    {
      return;
    }
    const captured = memo.getSnapshot();
    if (captured.mode !== "Edit")
    {
      return;
    }
    this.start();
    try
    {
      const text = await read(this.info.session);
      if (text !== null)
      {
        memo.replace(captured, prepareMemoPaste(captured, text));
      }
    }
    catch (reason)
    {
      this.callbacks.error(String(reason));
    }
    finally
    {
      this.finish();
    }
  }
  /** Select the complete memo without submitting or changing its contents. */
  selectAll(body: string, select: (range: TextEntryRange) => void): void
  {
    if (this.available)
    {
      select({ start: 0, end: body.length, direction: "forward" });
    }
  }
  private start()
  {
    this.running = true;
    this.callbacks.busy(true);
    this.callbacks.error("");
  }
  private finish()
  {
    this.running = false;
    this.callbacks.busy(false);
  }
  private close(accepted: boolean)
  {
    this.closed = true;
    this.callbacks.close(accepted);
  }
  async send(action: TextInsertionAction): Promise<void>
  {
    if (this.running || this.closed)
    {
      return;
    }
    const invalid = action.type !== "cancel" ? textEntryError(action.body) : undefined;
    if (invalid)
    {
      this.callbacks.error(invalid);
      return;
    }
    this.start();
    try
    {
      await this.action(this.info.session, action);
      this.close(action.type !== "cancel");
    }
    catch (reason)
    {
      if (action.type === "cancel")
      {
        this.close(false);
      }
      else
      {
        this.callbacks.error(String(reason));
      }
    }
    finally
    {
      this.finish();
    }
  }
  async help(): Promise<void>
  {
    if (this.running || this.closed || this.info.helpAvailable !== true)
    {
      return;
    }
    this.start();
    try
    {
      await this.showHelp(this.info.session);
    }
    catch (reason)
    {
      this.callbacks.error(String(reason));
    }
    finally
    {
      this.finish();
    }
  }
}
