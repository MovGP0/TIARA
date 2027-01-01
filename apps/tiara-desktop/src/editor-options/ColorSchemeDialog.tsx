import { useLayoutEffect, useRef, useState } from "react";
import { saveEditorColorSchemes } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { Dialog } from "../shared/Dialog";
import { defaults, roles, sources, type ColorSchemes, type Scheme } from "./colorSchemes";
import { previewPalette } from "./schemeDisplay";
import "./color-schemes.css";

interface Props {
  initial: ColorSchemes;
  onClose: (updated?: ColorSchemes) => void;
}

type Prompt = { action: "Add" | "Copy" | "Rename" | "Delete"; suggested: string; reserved: string[] };
type NameResponse = { name: string; error: string };
type SchemeCommand = { Preview: Scheme | null } | { Prompt: Prompt } | { Save: { definitions: Scheme[]; active: string } };
type SchemeQuery = "Save" | { Finish: { action: Prompt["action"]; name: string; id: string } };

function SchemeAction({ prompt, finish }: { prompt: Prompt; finish: (name?: string) => void })
{
  const [response, setResponse] = useState<NameResponse>();
  return <Dialog title={prompt.action + " scheme"} className="scheme-action" busy={false} showHelp={false}
    initialFocus={prompt.action === "Delete" ? "footer button" : "input"} helpAvailable={false}
    error={response?.error ?? ""} submitDisabled={!response || !!response.error}
    submitLabel={prompt.action} onCancel={() => finish()} onSubmit={() => finish(response?.name)}>
    <Rsx view="SchemeAction" snapshot={prompt} send={(reply: NameResponse) => setResponse(reply)} />
  </Dialog>;
}

export function ColorSchemeDialog({ initial, onClose }: Props)
{
  const [prompt, setPrompt] = useState<Prompt>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const sequence = useRef(0);
  const [request, setRequest] = useState<{ sequence: number; query: SchemeQuery }>();
  function ask(query: SchemeQuery) { setRequest({ sequence: ++sequence.current, query }); }
  useLayoutEffect(() => () => previewPalette(null), []);

  async function send(command: SchemeCommand)
  {
    if ("Prompt" in command) return setPrompt(command.Prompt);
    if ("Preview" in command) {
      previewPalette(command.Preview && { scheme: command.Preview, autoShape: initial.autoShape });
      return;
    }
    setBusy(true);
    setError("");
    try {
      await saveEditorColorSchemes(command.Save.definitions);
      onClose({ ...initial, ...command.Save });
    } catch (reason) { setError(String(reason)); setBusy(false); }
  }
  return <><Dialog title="Color Schemes" className="color-schemes" busy={busy} showHelp={false}
    initialFocus="select" helpAvailable={false} error={error} onCancel={() => onClose()} onSubmit={() => ask("Save")}>
    <Rsx view="ColorSchemeDialog" send={send} snapshot={{ initial, defaults, roles, sources, request }} />
  </Dialog>
  {prompt && <SchemeAction prompt={prompt} finish={name => {
    setPrompt(undefined);
    if (name) {
      const { action } = prompt;
      const id = action === "Add" || action === "Copy" ? crypto.randomUUID() : "";
      ask({ Finish: { action, name, id } });
    }
  }} />}</>;
}
