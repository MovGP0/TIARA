import type { TextEntryRange } from "./types.ts";
import type { TextFormat } from "../formatted-text/types.ts";
import { ANCHOR_TEMPLATE, SYMBOL_TEMPLATE, EXPONENT_TEMPLATE, FRACTION_TEMPLATE, INDEX_TEMPLATE, SPECIAL_CHARACTER_TEMPLATE, textEntryError } from "./domain.ts";
import { selectedMemoText } from "./copy.ts";
import { prepareEquationSource } from "./files.ts";

export type TextMemoMode = "View" | "Edit";
export interface TextMemoSnapshot
{
  readonly body: string;
  readonly range: Readonly<TextEntryRange>;
  readonly mode: TextMemoMode;
  readonly revision: number;
  readonly canUndo: boolean;
  readonly canRedo: boolean;
  readonly textFormat: TextFormat;
}

interface Fragment
{
  body: string;
  range: Readonly<TextEntryRange>;
  textFormat: TextFormat;
}
interface MemoEdit
{
  before: Fragment;
  after: Fragment;
}

function validateRange(body: string, range: TextEntryRange)
{
  if (!Number.isInteger(range.start) || !Number.isInteger(range.end) || range.start < 0 || range.end < range.start || range.end > body.length ||
    !["none", "forward", "backward"].includes(range.direction))
  {
    throw new Error("The text selection is no longer valid.");
  }
}

/** Dialog-local edits and history; no schematic or clipboard effects. */
export class TextMemo
{
  private undoHistory: MemoEdit[] = [];
  private redoHistory: MemoEdit[] = [];
  private listeners = new Set<() => void>();
  private state: TextMemoSnapshot;

  constructor(body = "", textFormat: TextFormat = "Plain")
  {
    this.state = Object.freeze({ body, range: Object.freeze({ start: 0, end: 0, direction: "none" }),
      mode: "Edit", revision: 0, canUndo: false, canRedo: false, textFormat });
  }

  getSnapshot = (): TextMemoSnapshot => this.state;
  subscribe = (listener: () => void): (() => void) =>
  {
    this.listeners.add(listener);
    return () => { this.listeners.delete(listener); };
  };

  private publish(body: string, range: TextEntryRange, mode: TextMemoMode, revision: number, textFormat = this.state.textFormat)
  {
    this.state = Object.freeze({ body, range: Object.freeze({ ...range }), mode, revision, textFormat,
      canUndo: mode === "Edit" && this.undoHistory.length > 0, canRedo: mode === "Edit" && this.redoHistory.length > 0 });
    for (const listener of this.listeners)
    {
      listener();
    }
  }

  select(range: TextEntryRange): void
  {
    validateRange(this.state.body, range);
    const previous = this.state.range;
    if (range.start !== previous.start || range.end !== previous.end || range.direction !== previous.direction)
    {
      this.publish(this.state.body, range, this.state.mode, this.state.revision);
    }
  }

  changeMode(mode: TextMemoMode): void
  {
    if (mode !== this.state.mode)
    {
      this.publish(this.state.body, this.state.range, mode, this.state.revision + 1);
    }
  }

  /** Each input event or programmatic replacement forms one staged undo step. */
  input(body: string, range: TextEntryRange): boolean
  {
    if (this.state.mode !== "Edit")
    {
      return false;
    }
    return this.record(body, range, this.state.textFormat);
  }

  private record(body: string, range: TextEntryRange, textFormat: TextFormat, mode = this.state.mode): boolean
  {
    validateRange(body, range);
    if (body === this.state.body && textFormat === this.state.textFormat)
    {
      this.select(range);
      this.changeMode(mode);
      return false;
    }
    this.undoHistory.push({ before: { body: this.state.body, range: this.state.range, textFormat: this.state.textFormat },
      after: { body, range: { ...range }, textFormat } });
    this.redoHistory = [];
    this.publish(body, range, mode, this.state.revision + 1, textFormat);
    return true;
  }

  /** Refuse an asynchronous edit if its captured memo no longer owns the range. */
  replace(captured: TextMemoSnapshot, replacement: string): void
  {
    this.assertCurrent(captured);
    const { start, end } = captured.range;
    const caret = start + replacement.length;
    this.input(captured.body.slice(0, start) + replacement + captured.body.slice(end), { start: caret, end: caret, direction: "none" });
  }

  assertCurrent(captured: TextMemoSnapshot): void
  {
    this.assertUnchanged(captured);
    if (this.state.mode !== "Edit")
    {
      throw new Error("The text draft, selection or mode changed. Repeat the command.");
    }
  }

  assertUnchanged(captured: TextMemoSnapshot): void
  {
    if (this.state.mode !== captured.mode || this.state.revision !== captured.revision || this.state.body !== captured.body ||
      this.state.textFormat !== captured.textFormat || this.state.range.start !== captured.range.start || this.state.range.end !== captured.range.end ||
      this.state.range.direction !== captured.range.direction)
    {
      throw new Error("The text draft, selection or mode changed. Repeat the command.");
    }
  }

  /** Replace the entire memo, retaining its previous source and format for Undo. */
  loadFile(captured: TextMemoSnapshot, source: string, mode = captured.mode): boolean
  {
    this.assertUnchanged(captured);
    const body = prepareEquationSource(source);
    return this.record(body, { start: 0, end: 0, direction: "none" }, "Tina", mode);
  }

  insertSymbol(): boolean
  {
    return this.insertTemplate(SYMBOL_TEMPLATE);
  }

  insertFraction(): boolean
  {
    return this.insertTemplate(FRACTION_TEMPLATE);
  }

  insertExponent(): boolean
  {
    return this.insertTemplate(EXPONENT_TEMPLATE);
  }

  insertIndex(): boolean
  {
    return this.insertTemplate(INDEX_TEMPLATE);
  }

  insertSpecialCharacter(): boolean
  {
    return this.insertTemplate(SPECIAL_CHARACTER_TEMPLATE);
  }

  insertAnchor(): boolean
  {
    return this.insertTemplate(ANCHOR_TEMPLATE);
  }

  private insertTemplate(template: string): boolean
  {
    if (this.state.mode !== "Edit")
    {
      return false;
    }
    const start = this.state.range.start;
    const body = this.state.body.slice(0, start) + template + this.state.body.slice(start);
    selectedMemoText(body, { start: 0, end: body.length, direction: "forward" });
    const invalid = textEntryError(body);
    if (invalid)
    {
      throw new Error(invalid);
    }
    const caret = start + template.length;
    return this.record(body, { start: caret, end: caret, direction: "none" }, "Tina");
  }

  undo(): boolean
  {
    if (!this.state.canUndo)
    {
      return false;
    }
    const edit = this.undoHistory.pop()!;
    this.redoHistory.push(edit);
    this.publish(edit.before.body, edit.before.range, this.state.mode, this.state.revision + 1, edit.before.textFormat);
    return true;
  }

  redo(): boolean
  {
    if (!this.state.canRedo)
    {
      return false;
    }
    const edit = this.redoHistory.pop()!;
    this.undoHistory.push(edit);
    this.publish(edit.after.body, edit.after.range, this.state.mode, this.state.revision + 1, edit.after.textFormat);
    return true;
  }
}
