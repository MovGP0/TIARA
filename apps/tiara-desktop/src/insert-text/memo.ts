import { TextMemoSession } from "../wasm.ts";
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

function validateInsertion(body: string)
{
  selectedMemoText(body, { start: 0, end: body.length, direction: "forward" });
  const invalid = textEntryError(body);
  if (invalid) throw new Error(invalid);
}

/** Subscription adapter for the dialog-local Rust memo. */
export class TextMemo
{
  private readonly session: TextMemoSession;
  private readonly listeners = new Set<() => void>();
  private state!: TextMemoSnapshot;

  constructor(body = "", textFormat: TextFormat = "Plain")
  {
    this.session = new TextMemoSession(body, JSON.stringify(textFormat));
    this.publish(undefined);
  }

  getSnapshot = (): TextMemoSnapshot => this.state;
  subscribe = (listener: () => void): (() => void) =>
  {
    this.listeners.add(listener);
    return () => { this.listeners.delete(listener); };
  };

  private publish<T>(result: T): T {
    const snapshot = this.session.snapshot();
    if (snapshot !== undefined) {
      const state = JSON.parse(snapshot);
      this.state = Object.freeze({ ...state, body: this.session.body(), range: Object.freeze(state.range) });
      for (const listener of this.listeners) listener();
    }
    return result;
  }

  select(range: TextEntryRange): void {
    this.publish(this.session.select(JSON.stringify(range)));
  }

  changeMode(mode: TextMemoMode): void {
    this.publish(this.session.change_mode(JSON.stringify(mode)));
  }

  input(body: string, range: TextEntryRange): boolean {
    return this.publish(this.session.input(body, JSON.stringify(range)));
  }

  replace(captured: TextMemoSnapshot, replacement: string): void {
    this.assertCurrent(captured);
    this.publish(this.session.replace(replacement));
  }

  assertCurrent({ body, ...state }: TextMemoSnapshot): void {
    this.session.check(body, JSON.stringify(state), true);
  }

  assertUnchanged({ body, ...state }: TextMemoSnapshot): void {
    this.session.check(body, JSON.stringify(state), false);
  }

  loadFile(captured: TextMemoSnapshot, source: string, mode = captured.mode): boolean {
    this.assertUnchanged(captured);
    return this.publish(this.session.load(prepareEquationSource(source), JSON.stringify(mode)));
  }

  insertSymbol() { return this.insertTemplate(SYMBOL_TEMPLATE); }
  insertFraction() { return this.insertTemplate(FRACTION_TEMPLATE); }
  insertExponent() { return this.insertTemplate(EXPONENT_TEMPLATE); }
  insertIndex() { return this.insertTemplate(INDEX_TEMPLATE); }
  insertSpecialCharacter() { return this.insertTemplate(SPECIAL_CHARACTER_TEMPLATE); }
  insertAnchor() { return this.insertTemplate(ANCHOR_TEMPLATE); }

  private insertTemplate(template: string): boolean {
    return this.publish(this.session.insert(template, validateInsertion));
  }

  undo(): boolean { return this.publish(this.session.undo()); }
  redo(): boolean { return this.publish(this.session.redo()); }
}
