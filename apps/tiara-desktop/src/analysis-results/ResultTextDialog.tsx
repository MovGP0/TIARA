import { useLayoutEffect, useRef, useState } from "react";
import * as bridge from "../bridge";
import { Dialog } from "../shared/Dialog";
import { EXPONENT_TEMPLATE, FRACTION_TEMPLATE, INDEX_TEMPLATE, SPECIAL_CHARACTER_TEMPLATE, SYMBOL_TEMPLATE, textEntryError } from "../insert-text/domain";
import { FontFields } from "./AxisDialog";
import { ResultTextFigure } from "./ResultTextFigure";
import type { ResultTextContent, ResultTextDraft } from "./resultText";

const templates = [
  ["Fraction", FRACTION_TEMPLATE], ["Exponent", EXPONENT_TEMPLATE], ["Special character", SPECIAL_CHARACTER_TEMPLATE],
  ["Index", INDEX_TEMPLATE], ["Symbol", SYMBOL_TEMPLATE],
] as const;

export function ResultTextDialog({ initial, linked, editing, helpAvailable, onAccept, onCancel }: {
  initial: ResultTextDraft;
  editing: boolean;
  linked: boolean;
  helpAvailable: boolean;
  onAccept: (value: ResultTextContent) => Promise<void>;
  onCancel: () => void;
})
{
  const [draft, setDraft] = useState<ResultTextDraft>(() => ({
    body: initial.body, format: initial.format, font: initial.font, background: initial.background, border: initial.border,
  }));
  const [preview, setPreview] = useState<ResultTextContent["content"]>();
  const [previewBounds, setPreviewBounds] = useState({ width: 32, height: 32 });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const memo = useRef<HTMLTextAreaElement>(null);
  const focus = useRef<HTMLButtonElement | null>(null);
  useLayoutEffect(() =>
  {
    if (!busy && focus.current)
    {
      focus.current.focus();
      focus.current = null;
    }
  }, [busy]);
  function change(patch: Partial<ResultTextDraft>)
  {
    setDraft({ ...draft, ...patch });
    setError("");
  }
  function insert(text: string)
  {
    const pane = memo.current;
    if (!pane) { return; }
    const start = pane.selectionStart;
    change({ body: draft.body.slice(0, start) + text + draft.body.slice(start), format: "Tina" });
    requestAnimationFrame(() =>
    {
      memo.current?.focus();
      memo.current?.setSelectionRange(start + text.length, start + text.length);
    });
  }
  async function prepare(accept: boolean)
  {
    const invalid = textEntryError(draft.body);
    if (invalid) { setError(invalid); return; }
    setError(""); setBusy(true);
    try
    {
      const content = await bridge.prepareResultText(draft);
      if (accept) { await onAccept({ ...draft, content }); }
      else { setPreview(content); }
    }
    catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }
  return <Dialog title={editing ? "Text properties" : "Diagram text"} className="result-text-dialog" initialFocus="textarea"
    busy={busy} error={error} helpAvailable={helpAvailable} onCancel={onCancel} submitDisabled={!draft.body.length}
    onSubmit={() => { void prepare(true); }} onHelp={() => { void bridge.helpResultText().catch((reason) => setError(String(reason))); }}>
    <div role="toolbar" aria-label="Diagram text tools" className="result-text-tools">
      {preview ? <button type="button" onClick={() => setPreview(undefined)}>Edit</button>
        : <button type="button" onClick={() => { void prepare(false); }} disabled={!draft.body.length}>Preview</button>}
      {!preview && templates.map(([label, source]) => <button key={label} type="button" onClick={() => insert(source)}>{label}</button>)}
    </div>
    {preview
      ? <div className="result-text-preview" role="region" aria-label="Text preview"><svg aria-label="Formatted text preview" role="img"
        width={Math.ceil(previewBounds.width) + 2} height={Math.ceil(previewBounds.height) + 2}>
        <ResultTextFigure text={{ ...draft, content: preview }} onBounds={setPreviewBounds} />
      </svg></div>
      : <label className="dialog-field result-text-source">Text<textarea ref={memo} rows={5} value={draft.body} onChange={(event) => change({ body: event.target.value })} /></label>}
    <label className="dialog-check"><input type="checkbox" checked={draft.format === "Tina"}
      onChange={(event) => { setPreview(undefined); change({ format: event.target.checked ? "Tina" : "Plain" }); }} />TINA formatting</label>
    <div className="result-text-style">
      <FontFields label="Text" font={draft.font} onChange={(font) => change({ font })}
        onPick={async (font, themeColor, button) =>
        {
          focus.current = button; setBusy(true); setError("");
          try
          {
            const selected = await bridge.chooseAxisFont(font, themeColor);
            if (selected) { change({ font: selected }); }
          }
          catch (reason) { setError(String(reason)); }
          finally { setBusy(false); }
        }} />
      <fieldset className="dialog-options"><legend>Background and border</legend>
        <label className="dialog-check"><input type="checkbox" checked={draft.background !== null}
          onChange={(event) => change({ background: event.target.checked ? "#ffffff" : null })} />Background</label>
        <label className="dialog-field">Background color<input type="color" value={draft.background ?? "#ffffff"} disabled={draft.background === null}
          onChange={(event) => change({ background: event.target.value })} /></label>
        <label className="dialog-check"><input type="checkbox" checked={draft.border} disabled={linked} title={linked ? "Linked labels require a frame." : undefined} onChange={(event) => change({ border: event.target.checked })} />Border</label>
      </fieldset>
    </div>
  </Dialog>;
}
