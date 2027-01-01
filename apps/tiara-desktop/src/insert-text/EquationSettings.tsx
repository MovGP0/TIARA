import { useEffect, useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { TextProperties } from "../types";
import type { EquationNode, EquationText } from "../formatted-text/types";
import { Rsx } from "../instruments/Rsx";
import { defaultProperties } from "./appearance";
import { readAutoformat, saveAutoformat, type Autoformat } from "./autoformat";
import { StyledDrawing } from "./StyledDrawing";
import "./equation-settings.css";

interface Props
{
  initial?: TextProperties;
  onAccept: (value: TextProperties) => void;
  onCancel: () => void;
}

const text = (value: string): EquationNode[] => [{ type: "text", value }];
const sample: EquationText = {
  lines: [[{ type: "overlay", base: text("P"), accent: text("^") }, ...text(" = "),
    { type: "fraction", numerator: [{ type: "exponent", base: text("V"), exponent: text("2") }],
      denominator: [{ type: "index", base: text("R"), index: text("L") }] }]],
  lineHeight: 1, exponentSize: 0.7, exponentOverlap: 0.1, indexSize: 0.7, indexOverlap: 0.1, fractionDistance: 0.2, specialOverlap: 0.1,
};

type FontMessage = { FontEvent: { preview: TextProperties; accepted: TextProperties | null } };
type Message = { PreviewEvent: TextProperties | null } | { FontQuery: TextProperties }
  | { SaveCommand: { properties: TextProperties; autoformat: Autoformat } };
type Action = { FontResponse: TextProperties } | "SubmitCommand";

export function TextFontDialog({ initial = defaultProperties, onAccept, onCancel }: Props)
{
  const [font, setFont] = useState<FontMessage["FontEvent"]>();
  return <Dialog title="Font" busy={false} error="" showHelp={false} helpAvailable={false}
    initialFocus="input" className="equation-font" onCancel={onCancel} submitDisabled={!font?.accepted}
    onSubmit={() => { if (font?.accepted) { onAccept(font.accepted); } }}>
    <Rsx<FontMessage> view="TextFontDialog" snapshot={initial} send={message => setFont(message.FontEvent)}
      slots={{ sample: <StyledDrawing label="Font sample" properties={font?.preview ?? initial} content={sample} /> }} />
  </Dialog>;
}

export function EquationSettings({ initial = defaultProperties, onAccept, onCancel }: Props)
{
  const [saved] = useState(() => {
    try { return { value: readAutoformat(), error: "" }; }
    catch (error) { return { value: { enabled: true, rules: [] }, error: String(error) }; }
  });
  const [preview, setPreview] = useState(initial);
  const [font, setFont] = useState<TextProperties>();
  const [valid, setValid] = useState(true);
  const [error, setError] = useState(saved.error);
  const [request, setRequest] = useState<{ sequence: number; action: Action }>();
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  function ask(action: Action) {
    setRequest(previous => ({ sequence: (previous?.sequence ?? 0) + 1, action }));
  }
  function dispatch(message: Message) {
    if ("PreviewEvent" in message) {
      const next = message.PreviewEvent;
      setValid(!!next);
      window.clearTimeout(timer.current);
      if (next) { timer.current = window.setTimeout(() => setPreview(next), 200); }
    } else if ("FontQuery" in message) {
      setFont(message.FontQuery);
    } else {
      try { saveAutoformat(message.SaveCommand.autoformat); }
      catch (reason) { setError("Cannot save autoformat rules. " + String(reason)); return; }
      onAccept(message.SaveCommand.properties);
    }
  }
  return <>
    <Dialog title="Settings" className="equation-settings" busy={false} error={error} showHelp={false} helpAvailable={false}
      initialFocus="input" onCancel={onCancel} submitDisabled={!valid || !!saved.error} onSubmit={() => ask("SubmitCommand")}>
      <Rsx<Message> view="EquationSettings" snapshot={{ initial, request, saved: saved.value }} send={dispatch}
        slots={{ sample: <StyledDrawing label="Equation sample" properties={preview} content={sample} /> }} />
    </Dialog>
    {font && <TextFontDialog initial={font} onCancel={() => setFont(undefined)} onAccept={value => {
      window.clearTimeout(timer.current);
      setPreview(value);
      ask({ FontResponse: value });
      setFont(undefined);
    }} />}
  </>;
}
