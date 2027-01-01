import { Rsx } from "../instruments/Rsx";
import { useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { ScriptFont } from "./types";

const key = "tiara.python.editorFont";
const defaults: ScriptFont = { family: "monospace", size: 16, bold: false, italic: false };

export function editorFont(): ScriptFont
{
  try {
    const saved = JSON.parse(localStorage.getItem(key) ?? "null");
    if (saved && typeof saved.family === "string" && saved.family.length <= 128 &&
      Number.isFinite(saved.size) && saved.size >= 8 && saved.size <= 72 &&
      typeof saved.bold === "boolean" && typeof saved.italic === "boolean") { return saved; }
  } catch { /* Storage is optional in private windows. */ }
  return defaults;
}

interface Props {
  font: ScriptFont;
  onApply: (value: ScriptFont) => void;
  onClose: () => void;
}

export function saveEditorFont(value: ScriptFont)
{
  try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* Apply for this session. */ }
}

export function EditorSettings({ font, onApply, onClose }: Props)
{
  const [value, set] = useState(font);
  return <Dialog title="Editor settings" className="py-settings" busy={false} showHelp={false}
    helpAvailable={false} error="" submitLabel="Apply" onCancel={onClose} onSubmit={() => {
      saveEditorFont(value);
      onApply(value); onClose();
    }} actions={<button type="button" onClick={() => set(defaults)}>Reset defaults</button>}>
    <Rsx<ScriptFont> view="PythonFontControls" snapshot={{ value, settings: true }} send={set} />
  </Dialog>;
}

export function FontControls({ value, set }: { value: ScriptFont; set: (value: ScriptFont) => void })
{
  return <Rsx<ScriptFont> view="PythonFontControls" snapshot={{ value, settings: false }} send={set} />;
}
