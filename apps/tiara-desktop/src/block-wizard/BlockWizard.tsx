import { useEffect, useId, useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import { SymbolPreview } from "../Symbol";
import type { ModelPreview } from "../types";
import "./block-wizard.css";

export type BlockSpec = { name: string; top: string; right: string; bottom: string; left: string };

type Edge = "top" | "right" | "bottom" | "left";
type Step = 0 | 1;

interface Props
{
  initialName: string;
  editing?: { spec: BlockSpec; kind: "macro" | "block" };
  onPreview: (spec: BlockSpec) => Promise<ModelPreview>;
  onPlace: (spec: BlockSpec) => Promise<void>;
  onCancel: () => void;
}

const EDGES: readonly { key: Edge; label: string; rows: number }[] = [
  { key: "top", label: "Top pins", rows: 2 },
  { key: "right", label: "Right pins", rows: 5 },
  { key: "bottom", label: "Bottom pins", rows: 2 },
  { key: "left", label: "Left pins", rows: 5 },
];
const STEPS = ["Pins", "Symbol"] as const;
const TITLES = ["Name the block and its pins", "Edit the block symbol"] as const;
/** Limits enforced by the native block builder; checked here only to explain problems early. */
const MAX_PINS = 512;
const MAX_NAME = 128;
const PREVIEW_DELAY = 150;

function message(error: unknown): string
{
  return error instanceof Error ? error.message : String(error);
}

function length(text: string): number
{
  return [...text].length;
}

function clip(text: string): string
{
  return length(text) > 24 ? `${[...text].slice(0, 24).join("")}…` : text;
}

/** Pin names are separated by commas or line breaks; blank entries are ignored. */
function pinNames(text: string): string[]
{
  return text.split(/[,\r\n]+/).map((name) => name.trim()).filter(Boolean);
}

interface Check
{
  spec: BlockSpec;
  key: string;
  count: number;
  nameError: string;
  edgeErrors: Record<Edge, string>;
  countError: string;
  valid: boolean;
}

function check(fields: BlockSpec): Check
{
  const name = fields.name.trim();
  const nameError = !name ? "Enter a block name."
    : length(name) > MAX_NAME ? `The block name can have at most ${MAX_NAME} characters.` : "";
  const lists = { top: pinNames(fields.top), right: pinNames(fields.right), bottom: pinNames(fields.bottom), left: pinNames(fields.left) };
  const uses = new Map<string, number>();
  for (const { key } of EDGES) { for (const pin of lists[key]) { const folded = pin.toLowerCase(); uses.set(folded, (uses.get(folded) ?? 0) + 1); } }
  const edgeErrors = {} as Record<Edge, string>;
  for (const { key } of EDGES)
  {
    const long = lists[key].find((pin) => length(pin) > MAX_NAME);
    const repeated = [...new Map(lists[key].filter((pin) => (uses.get(pin.toLowerCase()) ?? 0) > 1).map((pin) => [pin.toLowerCase(), pin])).values()];
    edgeErrors[key] = long ? `Pin names can have at most ${MAX_NAME} characters (${clip(long)}).`
      : repeated.length ? `Use unique pin names. Check ${repeated.map(clip).join(", ")} for duplicates, ignoring case.` : "";
  }
  const count = EDGES.reduce((sum, { key }) => sum + lists[key].length, 0);
  const countError = count === 0 ? "Add at least one pin name to an edge."
    : count > MAX_PINS ? `A block can have at most ${MAX_PINS} pins. This one has ${count}.` : "";
  const spec: BlockSpec = { name, top: lists.top.join("\n"), right: lists.right.join("\n"), bottom: lists.bottom.join("\n"), left: lists.left.join("\n") };
  const valid = !nameError && !countError && EDGES.every(({ key }) => !edgeErrors[key]);
  return { spec, key: JSON.stringify(spec), count, nameError, edgeErrors, countError, valid };
}

function plural(count: number): string
{
  return `${count} pin${count === 1 ? "" : "s"}`;
}

export function BlockWizard({ initialName, editing, onPreview, onPlace, onCancel }: Props)
{
  const id = useId();
  const [step, setStep] = useState<Step>(editing ? 1 : 0);
  const [fields, setFields] = useState<BlockSpec>(editing?.spec ?? { name: initialName, top: "", right: "", bottom: "", left: "" });
  const [preview, setPreview] = useState<{ key: string; data: ModelPreview | null; error: string } | null>(null);
  const [checking, setChecking] = useState(false);
  const [attempted, setAttempted] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const live = useRef(true);
  const placing = useRef(false);
  /** Bumped when a pending OK check is superseded (edit, skip, cancel), so its late result is dropped. */
  const request = useRef(0);
  const heading = useRef<HTMLHeadingElement>(null);
  const nameInput = useRef<HTMLInputElement>(null);
  const shown = useRef<Step>(step);

  useEffect(() => { live.current = true; return () => { live.current = false; request.current += 1; }; }, []);
  useEffect(() =>
  {
    if (shown.current === step) { return; }
    shown.current = step;
    (step === 1 ? heading.current : nameInput.current)?.focus();
  }, [step]);

  const result = check(fields);
  const current = !!preview && preview.key === result.key;
  const canPlace = step === 1 && result.valid && current && !!preview?.data && !busy;

  function update(field: keyof BlockSpec, value: string)
  {
    if (checking) { request.current += 1; setChecking(false); }
    setError("");
    setFields((previous) => ({ ...previous, [field]: value }));
  }

  // Step 2 keeps the preview in step with the fields; results for superseded fields are dropped.
  useEffect(() =>
  {
    if (step !== 1 || !result.valid || preview?.key === result.key) { return; }
    const key = result.key;
    let active = true;
    const timer = setTimeout(() =>
    {
      onPreview(JSON.parse(key) as BlockSpec).then((data) => ({ data, error: "" }), (problem) => ({ data: null, error: message(problem) }))
        .then((outcome) => { if (active && live.current) { setPreview({ key, ...outcome }); } });
    }, PREVIEW_DELAY);
    return () => { active = false; clearTimeout(timer); };
  }, [step, result.valid, result.key, onPreview]);

  async function confirm()
  {
    setAttempted(true);
    if (!result.valid || checking) { return; }
    const token = ++request.current;
    const { key, spec } = result;
    setChecking(true); setError("");
    try
    {
      const data = await onPreview(spec);
      if (!live.current || token !== request.current) { return; }
      setPreview({ key, data, error: "" });
      setStep(1);
    }
    catch (problem)
    {
      if (live.current && token === request.current) { setError(message(problem)); }
    }
    finally
    {
      if (live.current && token === request.current) { setChecking(false); }
    }
  }

  function skip()
  {
    request.current += 1;
    setChecking(false); setAttempted(false); setError(""); setPreview(null);
    setFields({ name: initialName, top: "", right: "", bottom: "", left: "" });
    setStep(1);
  }

  function back()
  {
    setError("");
    setStep(0);
  }

  async function place()
  {
    if (!canPlace || placing.current) { return; }
    placing.current = true; setBusy(true); setError("");
    try { await onPlace(result.spec); }
    catch (problem) { if (live.current) { setError(message(problem)); } }
    finally { placing.current = false; if (live.current) { setBusy(false); } }
  }

  function edgeField(edge: (typeof EDGES)[number])
  {
    const problem = result.edgeErrors[edge.key];
    const problemId = `${id}-${edge.key}-problem`;
    return <label key={edge.key} className={`block-wizard-edge block-wizard-${edge.key}`}>
      <span>{edge.label}</span>
      <textarea aria-label={edge.label} rows={edge.rows} value={fields[edge.key]} spellCheck={false} autoComplete="off"
        placeholder={edge.key === "left" ? "IN1, IN2" : edge.key === "right" ? "OUT, ~Q~" : ""}
        aria-invalid={!!problem || undefined} aria-describedby={`${id}-hint${problem ? ` ${problemId}` : ""}`}
        onChange={(event) => update(edge.key, event.target.value)}
        onKeyDown={(event) =>
        {
          if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) { event.preventDefault(); event.currentTarget.form?.requestSubmit(); }
        }} />
      {problem && <span id={problemId} className="block-wizard-problem">{problem}</span>}
    </label>;
  }

  function nameField(ref?: typeof nameInput)
  {
    const problemId = `${id}-name-problem`;
    return <label className="block-wizard-name">
      <span>Block name</span>
      <input ref={ref} aria-label="Block name" value={fields.name} spellCheck={false} autoComplete="off"
        aria-invalid={!!result.nameError || undefined} aria-describedby={result.nameError ? problemId : undefined}
        onChange={(event) => update("name", event.target.value)} />
      {result.nameError && <span id={problemId} className="block-wizard-problem">{result.nameError}</span>}
    </label>;
  }

  function previewPanel()
  {
    const stale = result.valid && !current;
    const status = !result.valid ? (result.count === 0 ? "Add pin names to an edge to preview the block." : "Fix the problems to update the preview.")
      : stale ? "Updating preview…" : preview?.error || `${plural(result.count)}`;
    const problem = (result.valid && !stale && !!preview?.error) || (!!result.countError && result.count > 0);
    return <figure className="block-wizard-preview" aria-label="Block symbol preview" aria-busy={stale}>
      {preview?.data
        ? <div className={`model-symbol-preview${current && !preview.error ? "" : " block-wizard-stale"}`}>
          <SymbolPreview part={preview.data.part} symbol={preview.data.symbol} native={false} /></div>
        : <div className="block-wizard-placeholder" aria-hidden="true" />}
      <figcaption className={problem ? "block-wizard-problem" : "block-wizard-hint"} role={problem && editing ? "alert" : "status"}>
        {result.countError && result.count > 0 ? result.countError : status}</figcaption>
    </figure>;
  }

  const countNote = (attempted || result.count > MAX_PINS) && result.countError
    ? <p className="block-wizard-problem" role="alert">{result.countError}</p>
    : <p className="block-wizard-hint" role="status">{checking ? "Checking the block…" : plural(result.count)}</p>;

  const actions = editing ? undefined : step === 0
    ? <button type="button" className="block-wizard-skip" disabled={busy} onClick={skip}>Skip Wizard</button>
    : <button type="button" className="block-wizard-back" disabled={busy} onClick={back}>Back</button>;

  return <Dialog title={editing ? "Edit Symbol" : "Block Wizard"} className="block-wizard" busy={busy} error={error} helpAvailable={false} showHelp={false}
    initialFocus=".block-wizard-name input" actions={actions}
    submitLabel={editing ? "Apply" : step === 0 ? (checking ? "Checking…" : "OK") : "Place"}
    submitDisabled={step === 0 ? checking : !canPlace}
    onSubmit={() => void (step === 0 ? confirm() : place())} onCancel={onCancel}>
    {!editing && <ol className="block-wizard-steps" aria-label="Wizard steps">
      {STEPS.map((label, index) => <li key={label} aria-current={index === step ? "step" : undefined}>{index + 1}. {label}</li>)}
    </ol>}
    <h3 ref={heading} tabIndex={-1} className="block-wizard-title">{editing ? "Move pins by name or rename them in place" : TITLES[step]}</h3>
    <div className={`block-wizard-layout${step === 1 ? " block-wizard-editor" : ""}`} aria-busy={checking || undefined}>
      {EDGES.map(edgeField)}
      <div className="block-wizard-center">
        {step === 0
          ? <div className="block-wizard-outline">{nameField(nameInput)}</div>
          : <>{nameField()}{previewPanel()}</>}
      </div>
    </div>
    <p id={`${id}-hint`} className="block-wizard-hint">
      {editing && (editing.kind === "macro" ? "Keep one pin per source terminal. " : "Disconnect a pin on both sheets before removing it. ")}
      Separate pin names with commas or new lines. Wrap text in paired tildes, like <code>~Q~</code>, to draw an overbar. Edges may be left empty. Ctrl+Enter confirms from a pin list.</p>
    {step === 0 && countNote}
  </Dialog>;
}
