import { useEffect, useId, useMemo, useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import { SourceCode } from "../shared/SourceCode";
import { SymbolPreview } from "../Symbol";
import type { ModelPreview } from "../types";
import { Rsx } from "../instruments/Rsx";
import type { MacroPin, MacroRequest, MacroShape, MacroSource, MacroSpec, WizardProps } from "./types";
import "./macro-wizard.css";

type Step = 0 | 1 | 2;
type Command =
  | { kind: "file" | "current" | "web" | "retry" | "embed" }
  | { kind: "member" | "choice" | "page"; index: number }
  | { kind: "address" | "name" | "search"; value: string }
  | { kind: "shape"; index: number | null; pins: MacroPin[] }
  | { kind: "pins"; pins: MacroPin[]; page: number };

const PREVIEW_DELAY = 150;
function message(error: unknown): string
{
  return error instanceof Error ? error.message : String(error);
}

function generatedPins(terminals: string[], inputs?: boolean[]): MacroPin[]
{
  const pins = terminals.map((name, terminal) => ({ name, terminal }));
  // Block symbols visit the right edge before the left. Keep the port index
  // even when input and output declarations are interleaved.
  return inputs ? pins.sort((a, b) => Number(inputs[a.terminal]) - Number(inputs[b.terminal])) : pins;
}

function validAddress(value: string): boolean
{
  try
  {
    const url = new URL(value);
    return /^https:\/\//i.test(value) && !url.username && !url.password;
  }
  catch { return false; }
}

export function MacroWizard({ onSource, onShapes, onPreview, onFinish, onCancel }: WizardProps)
{
  const id = useId();
  const [step, setStep] = useState<Step>(0);
  const [source, setSource] = useState<MacroSource | null>(null);
  const [web, setWeb] = useState(false);
  const [address, setAddress] = useState("");
  const [choice, setChoice] = useState(-1);
  const [name, setName] = useState("");
  const [embed, setEmbed] = useState(false);
  const [shapes, setShapes] = useState<{ list: MacroShape[] | null; error: string } | null>(null);
  const [shape, setShape] = useState<MacroShape | null>(null);
  const [search, setSearch] = useState("");
  const [pins, setPins] = useState<MacroPin[]>([]);
  const [pinPageStart, setPinPageStart] = useState(0);
  const [preview, setPreview] = useState<{ key: string; data: ModelPreview | null; error: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const live = useRef(true);
  const pending = useRef(false);
  /** Bumped whenever the source or the selected entry changes, so late completions are dropped. */
  const generation = useRef(0);
  useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);
  const entry = source?.choices[choice];
  const terminals = entry?.terminals ?? [];
  const hdl = source?.vhdlInputs ? "vhdl" : source?.verilogInputs ? "verilog" : undefined;
  const inputs = source?.vhdlInputs ?? source?.verilogInputs;
  const excerpt = useMemo(() => {
    if (!source || source.schematic || !entry) return "";
    if (hdl) return source.text;
    return source.text.split(/\r\n?|\n/).slice(Math.max(0, entry.line - 1), Math.max(entry.line, entry.endLine)).join("\n");
  }, [source, entry, hdl]);
  const embedded = !!source && (source.schematic || source.mustEmbed || (source.canEmbed && embed));
  const url = address.trim();
  const addressValid = web && validAddress(url);
  const generated = !shape;
  const trimmed = name.trim();
  const nameError = !entry ? "" : !trimmed ? "Enter a macro name." : /\s/.test(trimmed) ? "The macro name cannot contain spaces." : "";
  const seen = new Set<string>();
  const pinErrors = pins.map(pin =>
  {
    if (!generated) { return ""; }
    const key = pin.name.trim().toLowerCase();
    if (!key) { return "Enter a pin name."; }
    if (!seen.has(key)) { seen.add(key); return ""; }
    return hdl === "verilog" ? "Use a unique pin label. TIARA ignores case in labels. The Verilog port stays unchanged." : "Pin names must be unique.";
  });
  const permutation = pins.length === terminals.length && new Set(pins.map((pin) => pin.terminal)).size === terminals.length
    && pins.every((pin) => pin.terminal >= 0 && pin.terminal < terminals.length);
  const pinsValid = permutation && pinErrors.every((problem) => !problem);
  const symbolValid = shapes?.list != null && (generated || shapes.list.includes(shape));
  const stepValid = [!!entry && !nameError, symbolValid, symbolValid && pinsValid && !nameError][step];

  const spec = useMemo<MacroSpec | null>(() => source && entry
    ? { token: source.token, choice, name: trimmed, embed: embedded, device: shape?.device ?? null,
        ...(shape?.library ? { library: shape.library } : {}), ...(source.member != null ? { member: source.member } : {}), pins }
    : null, [source, entry, choice, trimmed, embedded, shape, pins]);
  const specKey = spec && step > 0 && pinsValid && !nameError ? JSON.stringify(spec) : "";

  function select(next: MacroSource, index: number)
  {
    generation.current += 1;
    const chosen = next.choices[index];
    setChoice(chosen ? index : -1);
    setName(chosen?.name ?? "");
    setShape(null);
    setSearch("");
    setPins(chosen ? generatedPins(chosen.terminals, next.vhdlInputs ?? next.verilogInputs) : []);
    setPinPageStart(0);
    setShapes(null);
    setPreview(null);
  }

  async function load(request: MacroRequest)
  {
    if (pending.current) { return; }
    pending.current = true; setBusy(true); setError("");
    try
    {
      const next = await onSource(request);
      if (!live.current || !next) { return; }
      setWeb(false);
      setAddress("");
      setSource(next);
      setEmbed(next.schematic || !!next.mustEmbed);
      select(next, next.choices.length === 1 ? 0 : -1);
      setStep(0);
    }
    catch (problem)
    {
      if (!live.current) { return; }
      if (request.kind === "member" && source)
      {
        // A failed switch must not leave the previous member available for saving.
        setSource({ ...source, member: null, choices: [], text: "" });
        select(source, -1);
      }
      else if (request.kind === "file" && !source?.current)
      {
        generation.current += 1;
        setSource(null); setChoice(-1); setPins([]); setPreview(null); setShapes(null);
      }
      setError(message(problem));
    }
    finally { pending.current = false; if (live.current) { setBusy(false); } }
  }

  async function finish()
  {
    if (!spec || pending.current || !stepValid || preview?.key !== specKey || !preview.data) { return; }
    pending.current = true; setBusy(true); setError("");
    try { await onFinish(spec); }
    catch (problem) { if (live.current) { setError(message(problem)); } }
    finally { pending.current = false; if (live.current) { setBusy(false); } }
  }

  // Installed symbols are loaded once per selected entry, when the shape page is first reached.
  useEffect(() =>
  {
    if (step === 0 || !source || !entry || shapes) { return; }
    const token = generation.current;
    setShapes({ list: null, error: "" });
    onShapes(source.token, choice).then((list) => ({
      list: list.filter(item => item.pins.length === entry.terminals.length),
      error: "",
    }), (problem) => ({ list: [], error: message(problem) }))
      .then((result) => { if (live.current && token === generation.current) { setShapes(result); } });
  }, [step, source, entry, choice, shapes, onShapes]);

  useEffect(() =>
  {
    if (!specKey || preview?.key === specKey) { return; }
    const token = generation.current;
    let current = true;
    const timer = setTimeout(() =>
    {
      onPreview(JSON.parse(specKey) as MacroSpec).then((data) => ({ data, error: "" }), (problem) => ({ data: null, error: message(problem) }))
        .then((result) => { if (current && live.current && token === generation.current) { setPreview({ key: specKey, ...result }); } });
    }, PREVIEW_DELAY);
    return () => { current = false; clearTimeout(timer); };
  }, [specKey, onPreview]);

  function dispatch(command: Command)
  {
    switch (command.kind)
    {
      case "file": case "current": void load({ kind: command.kind }); break;
      case "member": if (source) void load({ kind: "member", token: source.token, index: command.index }); break;
      case "choice": if (source) select(source, command.index); break;
      case "web": setWeb(!web); setAddress(""); setError(""); break;
      case "address": setAddress(command.value); setError(""); break;
      case "name": setName(command.value); break;
      case "embed": setEmbed(!embedded); break;
      case "retry": setShapes(null); break;
      case "search": setSearch(command.value); break;
      case "shape":
        setShape(command.index === null ? null : shapes?.list?.[command.index] ?? null);
        setPins(command.pins); setPinPageStart(0); break;
      case "page": setPinPageStart(command.index); break;
      case "pins": setPins(command.pins); setPinPageStart(command.page); break;
    }
  }

  function navigate(next: Step)
  {
    setError("");
    setStep(next);
  }

  const back = step > 0 && <button type="button" disabled={busy} onClick={() => navigate((step - 1) as Step)}>Back</button>;

  return <Dialog title="New Macro Wizard" className="macro-wizard" busy={busy} error={error} helpAvailable={false} showHelp={false}
    initialFocus=".macro-wizard-browse" submitLabel={web ? "Download…" : step === 2 ? "Save and place…" : "Next"}
    submitDisabled={web ? !addressValid : !stepValid || (step === 2 && (preview?.key !== specKey || !preview.data))}
    actions={back} onSubmit={() => web ? void load({ kind: "web", url }) : step === 2 ? void finish() : navigate((step + 1) as Step)} onCancel={onCancel}>
    <Rsx<Command> view="MacroWizard" send={dispatch}
      snapshot={{ id, step, web, address, addressValid, busy, source: source && { ...source, text: undefined,
        vhdlInputs: undefined, verilogInputs: undefined }, choice, name, nameError, embedded, inputs, hdl,
        shapes, selected: shape ? shapes?.list?.indexOf(shape) : null, search, pins, pinErrors, permutation,
        page: pinPageStart, stale: !!specKey && preview?.key !== specKey, valid: !!specKey,
        preview: !!preview?.data, previewError: preview?.error ?? "" }}
      slots={{
        excerpt: <SourceCode language={hdl ?? "spice"} className={step === 2 && hdl ? "macro-hdl" : undefined}
          aria-label="Source excerpt" tabIndex={0}>{excerpt}</SourceCode>,
        preview: preview?.data && <SymbolPreview part={preview.data.part} symbol={preview.data.symbol} native={false} />,
      }} />
  </Dialog>;
}
