import { useEffect, useMemo, useRef, useState } from "react";
import example from "../../examples/image-import/Divider.png?url";
import { Dialog } from "../shared/Dialog";
import { scan } from "./scan";
import { Overlay } from "./Overlay";
import { groups, inspect, key, kinds, limits, nextReference, pins, sections, withPin,
  type Item, type Row, type Section } from "./review";
import type { Candidate, Kind, Point, Scan } from "./types";
import "./image-import.css";

interface Props { onClose: () => void; onImport: (name: string, circuit: Candidate) => Promise<void> }

const initialRow: Row = { section: "parts", index: 0 };

// The desktop CSP permits bundled images via img-src, but restricts fetch to IPC.
async function divider(): Promise<Blob>
{
  const image = new Image();
  image.src = example;
  await image.decode();
  const canvas = document.createElement("canvas");
  canvas.width = image.naturalWidth;
  canvas.height = image.naturalHeight;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("Cannot read the divider example.");
  context.drawImage(image, 0, 0);
  return new Promise((resolve, reject) => canvas.toBlob(blob => {
    if (blob) resolve(blob);
    else reject(new Error("Cannot read the divider example."));
  }));
}

export function ImageImportDialog({ onClose, onImport }: Props)
{
  const file = useRef<HTMLInputElement>(null);
  const active = useRef<HTMLButtonElement>(null);
  const [image, setImage] = useState<Scan>();
  const [name, setName] = useState("");
  const [circuit, setCircuit] = useState<Candidate>({ parts: [], wires: [], labels: [] });
  const [selected, select] = useState(initialRow);
  const [visible, setVisible] = useState(true);
  const [zoom, setZoom] = useState(100);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [reviewed, setReviewed] = useState(false);
  const [replacement, setReplacement] = useState<File | "example">();
  const { section, index } = selected;
  const items = circuit[section];
  const item: Item | undefined = items[index];
  const check = useMemo(() => image && inspect(image, circuit), [image, circuit]);
  const junction = section === "wires" && check?.junctions.get(index);
  const problem = check?.problem;
  const names = circuit.labels.map(label => label.text).filter(Boolean);
  const repeated = new Set(names).size < names.length;
  const validName = !!name.trim() && !/[/\\]/.test(name);
  const valid = !!image && !problem && validName && !!circuit.parts.length && !replacement;
  useEffect(() => { active.current?.scrollIntoView({ block: "nearest" }); }, [section, index, image]);

  async function load(input: File | "example", confirmed = false)
  {
    if (busy) return;
    if (!confirmed && image && circuit !== image.circuit) { setReplacement(input); return; }
    setReplacement(undefined);
    setBusy(true);
    setError("");
    setReviewed(false);
    try {
      const blob = input === "example" ? await divider() : input;
      const result = await scan(blob);
      setName(input === "example" ? "Divider" : input.name.replace(/\.[^.]+$/, ""));
      setImage(result);
      setCircuit(result.circuit);
      select({ section: groups.find(group => result.circuit[group].length) ?? "parts", index: 0 });
      setVisible(true);
      setZoom(100);
    } catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }

  async function submit()
  {
    if (!valid || busy || !reviewed) return;
    setError("");
    setBusy(true);
    try { await onImport(name.trim(), circuit); }
    catch (reason) { setError(String(reason)); setReviewed(false); }
    finally { setBusy(false); }
  }

  function edit(next: Candidate)
  {
    setReviewed(false);
    setError("");
    setReplacement(undefined);
    setCircuit(next);
  }
  function change(next: Item)
  {
    edit({ ...circuit, [section]: items.map((old, i) => i === index ? next : old) });
  }
  function move(pin: number, point: Point)
  {
    if (item) change(withPin(item, pin, point));
  }
  function remove()
  {
    edit({ ...circuit, [section]: items.filter((_, i) => i !== index) });
    select({ section, index: Math.max(0, Math.min(index, items.length - 2)) });
  }
  function add(group: Section)
  {
    if (!image || circuit[group].length >= limits[group]) return;
    const y = Math.floor(image.height / 2);
    const a = { x: Math.floor(image.width * .42), y };
    const b = { x: Math.floor(image.width * .58), y };
    const next = group === "parts" ? { kind: "R", label: nextReference(circuit, "R"), value: "", a, b }
      : group === "labels" ? { text: "", at: item ? pins(item)[0] : a } : { a, b };
    edit({ ...circuit, [group]: [...circuit[group], next] });
    select({ section: group, index: circuit[group].length });
    setVisible(true);
  }
  function kindChanged(kind: Kind)
  {
    if (!item || !("kind" in item)) return;
    const label = nextReference(circuit, kind);
    change({ ...item, kind, label, value: "", b: kind === "GND" ? item.a : item.b });
  }

  function editor()
  {
    if (!image || !item) return null;
    const voltage = "kind" in item && item.kind === "V";
    return <div className="image-editor">
      {"kind" in item && <div className="image-fields">
        <label>Kind<select value={item.kind} onChange={event => kindChanged(event.target.value as Kind)}>
          {Object.entries(kinds).map(([id, title]) => <option key={id} value={id}>{title}</option>)}
        </select></label>
        {item.kind !== "GND" && <>
          <label>Reference<input value={item.label} onChange={e => change({ ...item, label: e.target.value })} /></label>
          <label>Value<input value={item.value} placeholder={{ V: "10V", R: "1k", L: "1m", C: "100n" }[item.kind]}
            onChange={e => change({ ...item, value: e.target.value })} /></label>
        </>}
      </div>}
      {"text" in item && <label>Net name<input value={item.text} onChange={e => change({ ...item, text: e.target.value })} /></label>}
      {pins(item).map((point, pin) => {
        const label = voltage ? (pin ? "B (−)" : "A (+)") : pin ? "B" : "A";
        return <div key={pin} className="image-coordinates"><strong>{label}</strong>
          {(["x", "y"] as const).map(axis => <label key={axis}>{axis.toUpperCase()}
            <input aria-label={`${label} ${axis.toUpperCase()}`} type="number" step={1} min={0}
              max={(axis === "x" ? image.width : image.height) - 1} value={Number.isFinite(point[axis]) ? point[axis] : ""}
              onChange={e => move(pin, { ...point, [axis]: e.target.valueAsNumber })} />
          </label>)}
        </div>;
      })}
      <div className="image-actions">
        {voltage && <button type="button" onClick={() => change({ ...item, a: item.b, b: item.a })}>Swap polarity</button>}
        {junction && <button type="button" disabled={circuit.wires.length >= limits.wires} onClick={() => {
          const wires = [...circuit.wires];
          const { a, b } = wires[index];
          wires.splice(index, 1, { a, b: junction }, { a: junction, b });
          edit({ ...circuit, wires });
        }}>Split at ({key(junction)})</button>}
        <button type="button" onClick={remove}>Remove</button>
      </div>
    </div>;
  }

  return <Dialog title="Import Schematic Image" className="image-import" busy={busy} error={error}
    initialFocus=".image-load" showHelp={false} helpAvailable={false} onCancel={onClose}
    onSubmit={() => void submit()} submitLabel="Create draft" submitDisabled={!valid || !reviewed}>
    <div className="image-actions">
      <input hidden ref={file} type="file" aria-label="Schematic image file" accept="image/png,image/jpeg,image/webp"
        onChange={event => {
          const chosen = event.target.files?.[0];
          event.target.value = "";
          if (chosen) void load(chosen);
        }} />
      <button className="image-load" type="button" onClick={() => file.current?.click()}>Choose image…</button>
      <button type="button" onClick={() => void load("example")}>Use divider example</button>
      {image && <>
        <label>Drawing name<input maxLength={255} value={name} onChange={event => {
          setName(event.target.value); setError(""); setReviewed(false);
        }} /></label>
        <span className="toolbar-spacer" />
        <label><input type="checkbox" checked={visible} onChange={event => setVisible(event.target.checked)} />Show overlay</label>
        <button type="button" aria-label="Zoom out" disabled={zoom <= 100} onClick={() => setZoom(zoom - 50)}>−</button>
        <button type="button" title="Fit image" onClick={() => setZoom(100)}>{zoom}%</button>
        <button type="button" aria-label="Zoom in" disabled={zoom >= 400} onClick={() => setZoom(zoom + 50)}>+</button>
      </>}
    </div>
    {replacement && <div role="alert" className="image-actions">
      Replace the edited circuit?
      <button type="button" onClick={() => setReplacement(undefined)}>Keep editing</button>
      <button type="button" onClick={() => void load(replacement, true)}>Replace</button>
    </div>}
    {image && check ? <>
      <div className="image-workspace">
        <div className="image-preview">
          <Overlay image={image} circuit={circuit} selected={selected} select={select} visible={visible} zoom={zoom} move={move} />
          <div className="image-key">
            <span>Components</span><span>Wires</span><span>Net labels</span><span>Selected</span>
            <span>{image.width} × {image.height} px</span>
          </div>
          <p>Drag the selected handles or enter pixel coordinates. Hold Alt to disable snapping.
            Connections require matching endpoints. Check polarity and every wire junction.</p>
        </div>
        <div className="image-review">
          <div className="image-sections">{groups.map(group =>
            <button type="button" key={group} aria-pressed={section === group} onClick={() => select({ section: group, index: 0 })}>
              {sections[group]} ({circuit[group].length})
            </button>)}</div>
          <div className="image-rows" aria-label={sections[section]} role="group">
            {items.length === 0 && <p>No {sections[section].toLowerCase()}.</p>}
            {items.map((entry, i) => <button key={i} type="button" aria-pressed={i === index}
              ref={i === index ? active : undefined} onClick={() => select({ section, index: i })}>
              {"kind" in entry ? <><b>{entry.label || "?"}</b><span>{kinds[entry.kind]}</span>{entry.value}</>
                : "text" in entry ? <><b>{entry.text || "?"}</b>{key(entry.at)}</>
                : <><b>Wire {i + 1}</b>{key(entry.a)} → {key(entry.b)}</>}
              {check.issues[section][i] && <strong title={check.issues[section][i]}>!</strong>}
            </button>)}
          </div>
          {editor()}
          <div className="image-actions">
            {groups.map(group => <button type="button" key={group} disabled={circuit[group].length >= limits[group]}
              onClick={() => add(group)}>Add {group === "parts" ? "component" : group === "labels" ? "label" : "wire"}</button>)}
          </div>
        </div>
      </div>
      <div className="image-feedback">
        {!validName && <p role="alert">Enter a drawing name without a path.</p>}
        {!circuit.parts.length && <p role="alert">Add a component before creating a draft.</p>}
        {problem && <button type="button" onClick={() => select(problem)}>
          {sections[problem.section]} · {problem.index + 1} — {problem.message}
        </button>}
        {check.open > 0 && <p>{check.open} open endpoint{check.open > 1 ? "s" : ""}. Check for missed connections.</p>}
        {repeated && <p>Matching net labels electrically connect their endpoints.</p>}
        {image.warnings.length > 0 && <details open>
          <summary>Initial scan warnings ({image.warnings.length})</summary>
          {image.warnings.map((warning, i) => <p key={i}>{warning}</p>)}
        </details>}
      </div>
      <label className="image-confirm"><input type="checkbox" disabled={!valid} checked={reviewed}
        onChange={event => setReviewed(event.target.checked)} />
        I checked the components, values, polarity, labels and connections against the original image.</label>
    </> : <p>{busy ? "Reading the image…" : "Choose a PNG, JPEG or WebP of a schematic with horizontal and vertical wires. Review the proposed circuit before creating a new editable draft."}</p>}
  </Dialog>;
}
