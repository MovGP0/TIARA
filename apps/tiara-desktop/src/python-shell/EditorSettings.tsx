import { useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { ScriptFont } from "./types";

const key = "tiara.python.editorFont";
const families = ["monospace", "Consolas", "Courier New", "Menlo", "DejaVu Sans Mono"];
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
    <FontControls value={value} set={set} />
    <p>Applies to this editor, new component code sessions and new scripts. Existing notes keep their saved style until you update them.</p>
  </Dialog>;
}

export function FontControls({ value, set }: { value: ScriptFont; set: (value: ScriptFont) => void })
{
  return <>
    <div className="py-controls">
      <label>Font<select aria-label="Editor font" value={value.family} onChange={event => set({ ...value, family: event.target.value })}>
        {[...new Set([...families, value.family])].map(name => <option key={name}>{name}</option>)}
      </select></label>
      <label>Size<select aria-label="Editor size" value={value.size} onChange={event => set({ ...value, size: Number(event.target.value) })}>
        {[...new Set([11, 12, 13, 14, 15, 16, 18, 20, 22, 24, value.size])].sort((a, b) => a - b).map(size =>
          <option value={size} key={size}>{Number(size.toFixed(2))} px</option>)}
      </select></label>
      <button type="button" aria-label="Bold" aria-pressed={value.bold} onClick={() => set({ ...value, bold: !value.bold })}><strong>B</strong></button>
      <button type="button" aria-label="Italic" aria-pressed={value.italic} onClick={() => set({ ...value, italic: !value.italic })}><em>I</em></button>
    </div>
    <pre style={{ fontFamily: value.family + ", monospace", fontSize: value.size, fontWeight: value.bold ? "bold" : "normal",
      fontStyle: value.italic ? "italic" : "normal" }}>voltage = current * r2</pre>
  </>;
}
