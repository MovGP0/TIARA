import { useState } from "react";
import { Dialog } from "../shared/Dialog";
import { colorInput, colorRef } from "./appearance";

const swatches = [
  "#ffffff", "#fef3c7", "#ffedd5", "#ffe4e6", "#f3e8ff", "#dbeafe", "#cffafe", "#dcfce7",
  "#e2e8f0", "#fde047", "#fb923c", "#fb7185", "#c084fc", "#60a5fa", "#2dd4bf", "#4ade80",
  "#1e293b", "#854d0e", "#9a3412", "#9f1239", "#6b21a8", "#1e40af", "#115e59", "#166534",
];

interface Props { initial: number; onAccept: (value: number) => void; onCancel: () => void }

export function BackgroundDialog({ initial, onAccept, onCancel }: Props)
{
  const [hex, setHex] = useState(() => colorInput(initial));
  const valid = /^#[a-f\d]{6}$/i.test(hex);
  return <Dialog title="Background color" busy={false} error={valid ? "" : "Enter a color such as #DBEAFE."}
    initialFocus="input[type=text]" showHelp={false} helpAvailable={false} className="text-background-dialog"
    onSubmit={() => onAccept(colorRef(hex))} submitDisabled={!valid} onCancel={onCancel}>
    <div className="text-swatches">{swatches.map(color =>
      <button type="button" key={color} aria-label={color} aria-pressed={hex.toLowerCase() === color}
        onClick={() => setHex(color)} style={{ backgroundColor: color }} />)}</div>
    <div className="text-color-entry">
      <label>Custom color<input type="color" value={valid ? hex : colorInput(initial)} onChange={event => setHex(event.target.value)} /></label>
      <label>Hex color<input type="text" maxLength={7} spellCheck={false} value={hex} onChange={event => setHex(event.target.value)} /></label>
    </div>
  </Dialog>;
}
