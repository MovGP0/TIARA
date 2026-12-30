import { useLayoutEffect, useState } from "react";
import { saveEditorColorSchemes } from "../bridge";
import { Dialog } from "../shared/Dialog";
import { available, defaults, roles, sources, type ColorSchemes, type Scheme } from "./colorSchemes";
import { paletteStyle, previewPalette } from "./schemeDisplay";
import "./color-schemes.css";

type Action = "Add" | "Copy" | "Rename" | "Delete";
interface Props {
  initial: ColorSchemes;
  onClose: (updated?: ColorSchemes) => void;
}

function Sample({ scheme }: { scheme: Scheme })
{
  return <svg viewBox="0 0 264 114" aria-label="Scheme sample" role="img" className="scheme-sample"
    style={paletteStyle({ scheme, autoShape: 0 })}>
    <defs>
      <pattern id="sample-grid" width="12" height="12" patternUnits="userSpaceOnUse">
        <circle cx="6" cy="6" r="1" fill="var(--grid)" />
      </pattern>
    </defs>
    <rect width="264" height="114" fill="url(#sample-grid)" />
    <g strokeWidth="2" fill="none">
      <path d="M18 54H90 M174 54H246 M210 54V90" stroke="var(--wire)" />
      <path d="M90 54H102 M162 54H174 M194 90H226 M200 96H220 M205 102H215" stroke="var(--symbol)" />
      <rect x="102" y="43" width="60" height="22" stroke="var(--symbol)" fill="var(--body-paper)" />
      {[90, 174].map(x => <circle key={x} cx={x} cy="54" r="3" stroke="var(--pin)" fill="var(--pin-center)" />)}
      <circle cx="210" cy="54" r="3.5" fill="var(--junction)" />
    </g>
    <text x="132" y="33" textAnchor="middle" fill="var(--reference)">R1</text>
    <text x="132" y="86" textAnchor="middle" fill="var(--value)">10 kΩ</text>
    <text x="18" y="43" fill="var(--net)">IN</text>
  </svg>;
}

function SchemeAction({ action, scheme, definitions, finish }: {
  action: Action; scheme: Scheme; definitions: Scheme[]; finish: (name?: string) => void;
})
{
  const [name, rename] = useState(action === "Add" ? "New Scheme" : scheme.name + (action === "Copy" ? " (copy)" : ""));
  const deleting = action === "Delete";
  const duplicate = definitions.some(item => (action !== "Rename" || item.id !== scheme.id)
    && item.name.toLowerCase() === name.trim().toLowerCase());
  const error = deleting ? "" : !name.trim() ? "Enter a name." : duplicate ? "This name is already in use." : "";
  return <Dialog title={action + " scheme"} className="scheme-action" busy={false} showHelp={false}
    initialFocus={deleting ? "footer button" : "input"} helpAvailable={false} error={error} submitDisabled={!!error}
    submitLabel={action} onCancel={() => finish()} onSubmit={() => finish(name.trim())}>
    {deleting ? <span>Delete “{scheme.name}”?</span> :
      <label>Scheme name<input value={name} onFocus={event => event.currentTarget.select()}
        onChange={event => rename(event.target.value)} /></label>}
  </Dialog>;
}

export function ColorSchemeDialog({ initial, onClose }: Props)
{
  const [definitions, setDefinitions] = useState(() => available(initial));
  const [selected, select] = useState(initial.active ?? definitions[0].id);
  const scheme = definitions.find(item => item.id === selected)!;
  const system = defaults.some(item => item.id === selected);
  const [preview, setPreview] = useState(true);
  const [mapping, setMapping] = useState(false);
  const [action, setAction] = useState<Action>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useLayoutEffect(() => {
    previewPalette(preview ? { scheme, autoShape: initial.autoShape } : null);
    return () => previewPalette(null);
  }, [preview, scheme, initial.autoShape]);

  function update(patch: Partial<Scheme>)
  {
    setDefinitions(definitions.map(item => item === scheme ? { ...scheme, ...patch } : item));
  }
  function finish(name?: string)
  {
    setAction(undefined);
    if (!name) { return; }
    if (action === "Delete") {
      const remaining = definitions.filter(item => item !== scheme);
      setDefinitions(remaining);
      select(remaining[0].id);
    } else if (action === "Rename") {
      update({ name });
    } else {
      const id = crypto.randomUUID();
      setDefinitions([...definitions, { ...(action === "Copy" ? scheme : defaults[0]), id, name, mode: "light" }]);
      select(id);
    }
  }
  function paint(index: number, value: string)
  {
    const key = mapping ? "mappings" : "colors";
    const next = [...scheme[key]];
    next[index] = value;
    update({ [key]: next });
  }
  async function save()
  {
    setBusy(true);
    setError("");
    try {
      await saveEditorColorSchemes(definitions);
      onClose({ ...initial, definitions, active: selected });
    } catch (reason) { setError(String(reason)); setBusy(false); }
  }
  return <><Dialog title="Color Schemes" className="color-schemes" busy={busy} showHelp={false}
    initialFocus="select" helpAvailable={false} error={error} onCancel={() => onClose()} onSubmit={() => void save()}>
    <div className="scheme-tools">
      <label>Scheme<select value={selected} onChange={event => select(event.target.value)}>
        {definitions.map(item => <option key={item.id} value={item.id}>{item.name}</option>)}
      </select></label>
      <div>{(["Add", "Copy", "Rename", "Delete"] as const).map(item =>
        <button type="button" key={item} disabled={system && item === "Delete"} onClick={() => setAction(item)}>{item}</button>)}</div>
      <div role="group" aria-label="Mode">Mode
        {(["light", "dark"] as const).map(mode => <label key={mode}>
          <input type="radio" name="scheme-mode" disabled={system} checked={scheme.mode === mode}
            onChange={() => update({ mode })} />{mode === "light" ? "Light" : "Dark"}</label>)}
      </div>
      <Sample scheme={scheme} />
      <label><input type="checkbox" checked={preview} onChange={event => setPreview(event.target.checked)} />Preview on sheet</label>
      <small>OK saves these definitions. In Editor Options, choose Apply or OK to switch the sheet to this scheme.</small>
    </div>
    <div className="scheme-colors">
      <div className="scheme-switch">
        <button type="button" aria-pressed={!mapping} onClick={() => setMapping(false)}>Sheet colors</button>
        <button type="button" aria-pressed={mapping} onClick={() => setMapping(true)}>Symbol mappings</button>
      </div>
      {mapping && <small>Replace matching native symbol colors on screen. Select the arrow to restore the original.</small>}
      <div className="scheme-swatches" key={String(mapping)}>
        {(mapping ? sources : roles.map(([name]) => name)).map((label, index) => {
          const value = (mapping ? scheme.mappings : scheme.colors)[index];
          return <div key={label}>
            {mapping && <button type="button" aria-label={"Reset " + label} title="Restore original color"
              onClick={() => paint(index, label)}><i style={{ background: label }} />→</button>}
            <label>{label}<input type="color" aria-label={mapping ? "Replace " + label : label}
              value={value} onChange={event => paint(index, event.target.value)} /><code>{value}</code></label>
          </div>;
        })}
      </div>
    </div>
  </Dialog>
  {action && <SchemeAction action={action} scheme={scheme} definitions={definitions} finish={finish} />}</>;
}
