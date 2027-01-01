import { useLayoutEffect, useRef, useState } from "react";
import * as bridge from "../bridge";
import { Dialog } from "../shared/Dialog";
import { Rsx } from "../instruments/Rsx";
import { FontFields } from "./AxisDialog";
import { ResultTextFigure } from "./ResultTextFigure";
import type { ResultTextContent, ResultTextDraft } from "./resultText";

type Message = "EditCommand" | { ErrorEvent: string }
  | { PrepareQuery: { draft: ResultTextDraft; accept: boolean } }
  | { ChangeEvent: { empty: boolean; background: string | null; border: boolean } };

export function ResultTextDialog({ initial, linked, editing, helpAvailable, onAccept, onCancel }: {
  initial: ResultTextDraft;
  editing: boolean;
  linked: boolean;
  helpAvailable: boolean;
  onAccept: (value: ResultTextContent) => Promise<void>;
  onCancel: () => void;
})
{
  const [submit, request] = useState(0);
  const [font, setFont] = useState(initial.font);
  const [empty, setEmpty] = useState(!initial.body);
  const [preview, setPreview] = useState<ResultTextContent>();
  const [previewBounds, setPreviewBounds] = useState({ width: 32, height: 32 });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const focus = useRef<HTMLButtonElement | null>(null);
  useLayoutEffect(() =>
  {
    if (!busy && focus.current)
    {
      focus.current.focus();
      focus.current = null;
    }
  }, [busy]);
  async function dispatch(message: Message) {
    if (message === "EditCommand") { setPreview(undefined); return; }
    if ("ErrorEvent" in message) { setError(message.ErrorEvent); return; }
    setError("");
    if ("ChangeEvent" in message) {
      const { empty, background, border } = message.ChangeEvent;
      setEmpty(empty);
      setPreview(previous => previous && { ...previous, background, border });
      return;
    }
    const { draft, accept } = message.PrepareQuery;
    setBusy(true);
    try {
      const content = await bridge.prepareResultText(draft);
      if (accept) { await onAccept({ ...draft, content }); }
      else { setPreview({ ...draft, content }); }
    } catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }
  return <Dialog title={editing ? "Text properties" : "Diagram text"} className="result-text-dialog" initialFocus="textarea"
    busy={busy} error={error} helpAvailable={helpAvailable} onCancel={onCancel} submitDisabled={empty}
    onSubmit={() => request(previous => previous + 1)}
    onHelp={() => void bridge.helpResultText().catch(reason => setError(String(reason)))}>
    <Rsx<Message> view="ResultTextDialog" snapshot={{ initial, linked, font, preview: !!preview, submit }} send={dispatch}
      slots={{
        preview: preview && <svg aria-label="Formatted text preview" role="img"
          width={Math.ceil(previewBounds.width) + 2} height={Math.ceil(previewBounds.height) + 2}>
          <ResultTextFigure text={{ ...preview, font }} onBounds={setPreviewBounds} />
        </svg>,
        font: <FontFields label="Text" font={font} onChange={value => { setFont(value); setError(""); }}
          onPick={async (value, themeColor, button) => {
            focus.current = button; setBusy(true); setError("");
            try {
              const selected = await bridge.chooseAxisFont(value, themeColor);
              if (selected) { setFont(selected); }
            } catch (reason) { setError(String(reason)); }
            finally { setBusy(false); }
          }} />,
      }} />
  </Dialog>;
}
