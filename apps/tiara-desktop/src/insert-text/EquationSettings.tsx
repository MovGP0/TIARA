import { useEffect, useState } from "react";
import { Dialog } from "../shared/Dialog";
import type { TextProperties } from "../types";
import type { EquationNode, EquationText } from "../formatted-text/types";
import { colorInput, colorRef, defaultProperties } from "./appearance";
import { readAutoformat, saveAutoformat } from "./autoformat";
import { StyledDrawing } from "./StyledDrawing";
import "./equation-settings.css";

interface Props
{
  initial?: TextProperties;
  onAccept: (value: TextProperties) => void;
  onCancel: () => void;
}

const ratioLabels = ["Exponent relative size", "Exponent base overlap", "Index relative size",
  "Index label overlap", "Numerator/denominator distance", "Special overlap"];
const text = (value: string): EquationNode[] => [{ type: "text", value }];
const sample: EquationText = {
  lines: [[{ type: "overlay", base: text("P"), accent: text("^") }, ...text(" = "),
    { type: "fraction", numerator: [{ type: "exponent", base: text("V"), exponent: text("2") }],
      denominator: [{ type: "index", base: text("R"), index: text("L") }] }]],
  lineHeight: 1, exponentSize: 0.7, exponentOverlap: 0.1, indexSize: 0.7, indexOverlap: 0.1, fractionDistance: 0.2, specialOverlap: 0.1,
};

export function TextFontDialog({ initial = defaultProperties, onAccept, onCancel }: Props)
{
  const [font, setFont] = useState(initial);
  return <Dialog title="Font" busy={false} error="" showHelp={false} helpAvailable={false}
    initialFocus="input" className="equation-font" onCancel={onCancel} submitDisabled={!font.fontFamily.trim()}
    onSubmit={() => onAccept({ ...font, fontFamily: font.fontFamily.trim() })}>
    <div className="equation-font-inputs">
      <label>Font family<input required maxLength={254} list="equation-fonts" value={font.fontFamily}
        onChange={event => setFont({ ...font, fontFamily: event.target.value })} /></label>
      <datalist id="equation-fonts">{["Arial", "Calibri", "Cambria Math", "Consolas", "Georgia", "Times New Roman", "Verdana"]
        .map(name => <option key={name}>{name}</option>)}</datalist>
      <label>Size (pt)<input required type="number" min={1} max={512} value={font.fontSize || ""}
        onChange={event => setFont({ ...font, fontSize: Number(event.target.value) })} /></label>
      <label>Color<input type="color" value={colorInput(font.fontColor)}
        onChange={event => setFont({ ...font, fontColor: colorRef(event.target.value) })} /></label>
    </div>
    <div className="equation-font-styles">{["Bold", "Italic", "Underline", "Strikeout"].map((name, index) =>
      <label key={name}><input type="checkbox" checked={!!(font.fontStyle & (1 << index))}
        onChange={() => setFont({ ...font, fontStyle: (font.fontStyle ^ (1 << index)) >>> 0 })} />{name}</label>)}</div>
    <div className="equation-sample"><StyledDrawing label="Font sample" properties={font} content={sample} /></div>
  </Dialog>;
}

export function EquationSettings({ initial = defaultProperties, onAccept, onCancel }: Props)
{
  const [properties, setProperties] = useState(initial);
  const [preview, setPreview] = useState(initial);
  const [fontOpen, setFontOpen] = useState(false);
  const [saved] = useState(() =>
  {
    try { return { value: readAutoformat(), error: "" }; }
    catch (error) { return { value: { enabled: true, rules: [] }, error: String(error) }; }
  });
  const [enabled, setEnabled] = useState(saved.value.enabled);
  const [rules, setRules] = useState(() => Array.from({ length: Math.max(6, saved.value.rules.length + 1) },
    (_, index) => saved.value.rules[index] ?? { source: "", target: "" }));
  const [error, setError] = useState(saved.error);
  const valid = properties.ratios.every((value, i) => Number.isInteger(value) && value <= 500 && value >= (i === 0 || i === 2 ? 1 : 0));
  useEffect(() =>
  {
    if (!valid) { return; }
    const timer = window.setTimeout(() => setPreview(properties), 200);
    return () => window.clearTimeout(timer);
  }, [properties, valid]);

  return <>
    <Dialog title="Settings" className="equation-settings" busy={false} error={error} showHelp={false} helpAvailable={false}
      initialFocus="input" onCancel={onCancel} submitDisabled={!valid || !!saved.error} onSubmit={() =>
      {
        try { saveAutoformat({ enabled, rules }); }
        catch (reason) { setError("Cannot save autoformat rules. " + String(reason)); return; }
        onAccept(properties);
      }}>
      <div className="equation-settings-grid">
        <section>
          <div className="equation-font-summary"><strong>Font</strong>
            <span>{properties.fontFamily} · {properties.fontSize} pt</span>
            <button type="button" disabled={!valid} onClick={() => setFontOpen(true)}>Set…</button></div>
          <div className="equation-sample"><StyledDrawing label="Equation sample" properties={preview} content={sample} /></div>
          {ratioLabels.map((label, index) => <label key={label} className="equation-ratio">{label}
            <input type="number" min={index === 0 || index === 2 ? 1 : 0} max={500} required
              value={Number.isFinite(properties.ratios[index]) ? properties.ratios[index] : ""}
              onChange={event => setProperties({ ...properties, ratios: properties.ratios.map((v, i) => i === index ? event.target.valueAsNumber : v) })} />
            <span aria-hidden="true">%</span></label>)}
        </section>
        <section>
          <label className="equation-autoformat"><input type="checkbox" checked={enabled} onChange={event => setEnabled(event.target.checked)} />
            Autoformat Expression</label>
          <div className="equation-replacements">
            <table><thead><tr><th>Replace</th><th>With</th></tr></thead>
              <tbody>{rules.map((row, i) => <tr key={i}>{(["source", "target"] as const).map(field =>
                <td key={field}><input aria-label={`${field === "source" ? "Replace" : "With"} ${i + 1}`} value={row[field]}
                  onChange={event =>
                  {
                    const next = rules.slice();
                    next[i] = { ...row, [field]: event.target.value };
                    if (next.at(-1)?.source) { next.push({ source: "", target: "" }); }
                    setRules(next);
                  }} /></td>)}</tr>)}</tbody>
            </table>
          </div>
          <p className="dialog-hint">OK saves shared rules for new symbolic results. Font and spacing apply to this text.</p>
        </section>
      </div>
    </Dialog>
    {fontOpen && <TextFontDialog initial={properties} onCancel={() => setFontOpen(false)} onAccept={value =>
    {
      setProperties(value);
      if (valid) { setPreview(value); }
      setFontOpen(false);
    }} />}
  </>;
}
