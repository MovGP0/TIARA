import { useEffect, useId, useMemo, useRef, useState } from "react";
import { Dialog } from "../shared/Dialog";
import { SourceCode } from "../shared/SourceCode";
import { SymbolPreview } from "../Symbol";
import type { ModelPreview } from "../types";
import { hdlNames } from "./types";
import type { MacroPin, MacroRequest, MacroShape, MacroSource, MacroSpec, WizardProps } from "./types";
import "./macro-wizard.css";

type Step = 0 | 1 | 2;
const STEPS = ["Source", "Symbol", "Pins"] as const;
const TITLES = ["Choose a source", "Choose a symbol", "Map the pins"] as const;
const PREVIEW_DELAY = 150;
const PIN_PAGE_SIZE = 24;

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

function libraryName(shape: MacroShape): string
{
  return shape.library || "DEVICES";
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
  const heading = useRef<HTMLHeadingElement>(null);
  const shown = useRef<Step>(0);

  useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);
  useEffect(() =>
  {
    if (shown.current !== step) { shown.current = step; heading.current?.focus(); }
  }, [step]);

  const entry = source?.choices[choice];
  const terminals = entry?.terminals ?? [];
  const hdl = source?.vhdlInputs ? "vhdl" : source?.verilogInputs ? "verilog" : undefined;
  const inputs = source?.vhdlInputs ?? source?.verilogInputs;
  const vectors = hdl && terminals.some(name => /(?:\(\d+\)|\[\d+\])$/.test(name));
  const excerpt = useMemo(() => {
    if (!source || source.schematic || !entry) return "";
    if (hdl) return source.text;
    return source.text.split(/\r\n?|\n/).slice(Math.max(0, entry.line - 1), Math.max(entry.line, entry.endLine)).join("\n");
  }, [source, entry, hdl]);
  const embedded = !!source && (source.schematic || source.mustEmbed || (source.canEmbed && embed));
  const url = address.trim();
  const addressValid = web && validAddress(url);
  const generated = !shape;
  const matches = useMemo(() =>
  {
    const terms = search.trim().toLowerCase().split(/\s+/);
    if (!terms[0]) { return shapes?.list; }
    return shapes?.list?.filter(item =>
    {
      const text = [item.device, libraryName(item), ...(item.functions ?? [])].join(" ").toLowerCase();
      return terms.every(term => text.includes(term));
    });
  }, [shapes, search]);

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

  function chooseShape(next: MacroShape | null)
  {
    setPinPageStart(0);
    setShape(next);
    if (!next) { setPins(generatedPins(terminals, inputs)); return; }
    const key = (name: string) => hdl === "vhdl" ? name.toLowerCase() : name;
    const byName = new Map(terminals.map((terminal, index) => [key(terminal), index]));
    const matches = next.pins.map(pin => byName.get(key(pin)));
    const matchNames = !matches.includes(undefined) && new Set(matches).size === terminals.length;
    setPins(next.pins.map((name, index) => ({ name, terminal: matchNames ? matches[index]! : index })));
  }

  /** Reassigning a terminal swaps it with the row that held it, so the mapping stays a permutation. */
  function assign(row: number, terminal: number)
  {
    setPins((current) => current.map((pin, index) =>
      index === row ? { ...pin, terminal } : pin.terminal === terminal ? { ...pin, terminal: current[row].terminal } : pin));
  }

  function move(row: number, offset: number)
  {
    setPinPageStart(Math.floor((row + offset) / PIN_PAGE_SIZE) * PIN_PAGE_SIZE);
    setPins((current) =>
    {
      const target = row + offset;
      if (target < 0 || target >= current.length) { return current; }
      const next = [...current];
      [next[row], next[target]] = [next[target], next[row]];
      return next;
    });
  }

  function rename(row: number, value: string)
  {
    setPins((current) => current.map((pin, index) => index === row ? { ...pin, name: value } : pin));
  }

  function navigate(next: Step)
  {
    setError("");
    setStep(next);
  }

  const back = step > 0 && <button type="button" disabled={busy} onClick={() => navigate((step - 1) as Step)}>Back</button>;

  function sourcePage()
  {
    if (web)
    {
      return <div id={`${id}-web`}>
        <label className="macro-wizard-stack">SPICE model or ZIP address
          <input type="url" autoFocus autoComplete="off" spellCheck={false} placeholder="https://example.com/models.zip"
            value={address} aria-invalid={!!url && !addressValid} aria-describedby={`${id}-address`}
            onChange={event => { setAddress(event.target.value); setError(""); }} />
        </label>
        <p id={`${id}-address`} className={url && !addressValid ? "macro-wizard-problem" : "macro-wizard-hint"}>
          {busy ? "Waiting for confirmation or download…"
            : url && !addressValid ? "Use a direct HTTPS address without a username or password."
            : "Paste a direct HTTPS link. TIARA asks for confirmation before downloading and embeds the model for offline use."}
        </p>
        <button type="button" className="macro-wizard-return" onClick={() => { setWeb(false); setAddress(""); setError(""); }}>
          {source ? "Keep current source" : "Go back"}
        </button>
      </div>;
    }
    if (!source) { return <p className="macro-wizard-note">Browse for a schematic with named Macro Pins (.tsc or .tsm), a VHDL design (.vhd or .vhdl), Verilog module (.v), SystemVerilog module in the Verilog subset (.sv), SPICE model or ZIP.
      You can also use the current circuit with named Macro Pins or block terminals, or download a SPICE model.</p>; }
    return <>
      {!!source.members?.length && <label className="macro-wizard-stack">File in ZIP
        <select value={source.member ?? ""} aria-label="File in ZIP"
          onChange={event => void load({ kind: "member", token: source.token, index: Number(event.target.value) })}>
          <option value="" disabled>Choose a SPICE model file…</option>
          {source.members.map((member, index) => <option key={index} value={index}>{member}</option>)}
        </select>
      </label>}
      {!source.choices.length && !source.members?.length &&
        <p className="macro-wizard-note" role="status">No subcircuit models were found in this file. Choose another file.</p>}
      {source.choices.length > 1
        ? <label className="macro-wizard-stack">Model
          <select aria-label="Model" size={Math.min(6, source.choices.length)} value={choice < 0 ? "" : String(choice)}
            onChange={(event) => select(source, Number(event.target.value))}>
            {source.choices.map((item, index) =>
              <option key={index} value={index}>{item.name} ({item.terminals.length} terminal{item.terminals.length === 1 ? "" : "s"})</option>)}
          </select></label>
        : entry && <p className="macro-wizard-note">{hdl === "vhdl" ? "VHDL entity" : hdl === "verilog" ? "Verilog module" : "Model"} <strong>{entry.name}</strong></p>}
      {entry && <>
        <label className="dialog-field">Macro name
          <input aria-label="Macro name" value={name} spellCheck={false} aria-invalid={!!nameError || undefined}
            aria-describedby={`${id}-name`} onChange={(event) => setName(event.target.value)} />
        </label>
        <p id={`${id}-name`} className={nameError ? "macro-wizard-problem" : "macro-wizard-hint"}>
          {nameError || (inputs ? portSummary() : `Terminals: ${entry.terminals.join(", ") || "none"}`)}</p>
        {vectors && <p className="macro-wizard-hint">Each vector bit becomes a pin in the declared order, including ascending ranges.</p>}
        {!!entry.optionalTerminals?.length && <p className="macro-wizard-hint">
          Optional terminal defaults <code>{entry.optionalTerminals.map(([terminal, node]) => terminal + "=" + node).join(", ")}</code>
        </p>}
        <label className="macro-wizard-check">
          <input type="checkbox" checked={embedded} disabled={source.schematic || source.mustEmbed || !source.canEmbed}
            aria-describedby={`${id}-embed`} onChange={(event) => setEmbed(event.target.checked)} />Embed source in the document</label>
        <p id={`${id}-embed`} className="macro-wizard-hint">{source.current ? "The macro includes a copy of this sheet, including unsaved edits."
          : source.schematic && /\.tsc$/i.test(source.file) ? "TIARA saves the editable circuit and a copy of the original TSC file. Ordinary jumpers stay inside the macro."
          : source.schematic ? "Schematic macros are always embedded."
          : hdl ? `TIARA saves a copy of the ${hdlNames[hdl]} code in the macro. Use Edit Macro Properties to change a placed instance.`
          : source.mustEmbed ? "TIARA embeds the selected SPICE file. You can use this macro offline without the original download or ZIP."
          : !source.canEmbed ? "This source can only be linked." : embedded ? "A copy of the entire source file is stored in the macro." : "The macro links to the library file."}</p>
        {!source.schematic && <figure className="macro-wizard-excerpt">
          <figcaption>Lines {entry.line}–{entry.endLine}{entry.defaults && <> · Parameters <code>{entry.defaults}</code></>}</figcaption>
          <SourceCode language={hdl ?? "spice"} aria-label="Source excerpt" tabIndex={0}>{excerpt}</SourceCode>
        </figure>}
      </>}
    </>;
  }

  function portSummary()
  {
    const group = (input: boolean) => terminals.filter((_, index) => inputs?.[index] === input).join(", ") || "none";
    return `Inputs · ${group(true)} / Outputs · ${group(false)}`;
  }

  function shapePage()
  {
    const list = shapes?.list;
    return <fieldset className="macro-wizard-shapes">
      <legend>Symbol · {terminals.length} {terminals.length === 1 ? "pin" : "pins"}</legend>
      <label><input type="radio" name={`${id}-shape`} checked={generated} onChange={() => chooseShape(null)} />Generated symbol</label>
      {generated && inputs && <p className="macro-wizard-hint">Inputs appear on the left and outputs on the right.</p>}
      {!list ? <p className="macro-wizard-hint" role="status">Loading installed symbols…</p>
        : shapes?.error ? <p className="macro-wizard-problem" role="alert">{shapes.error}{" "}
          <button type="button" onClick={() => setShapes(null)}>Retry</button></p>
          : list.length === 0 ? <p className="macro-wizard-hint">No compatible installed symbols.</p>
            : <>
              <input type="search" aria-label="Search installed symbols" placeholder="Search by function, library or device"
                value={search} onChange={event => setSearch(event.target.value)} />
              <div className="macro-wizard-matches">
                {matches?.length ? matches.map(item =>
                  <label key={JSON.stringify([item.library, item.device])}>
                    <input type="radio" name={`${id}-shape`} checked={shape === item} onChange={() => chooseShape(item)} />
                    <span>{item.device} <small>{[libraryName(item), ...(item.functions ?? [])].join(" · ")}</small></span>
                  </label>)
                  : <p className="macro-wizard-hint" role="status">No symbols match the search.</p>}
              </div>
            </>}
    </fieldset>;
  }

  function pinPage()
  {
    const fixedSides = inputs && generated;
    const invalid = pinErrors.findIndex(Boolean);
    const canMove = (row: number, next: number) => pins[next] && (!fixedSides || inputs[pins[row].terminal] === inputs[pins[next].terminal]);
    return <>
      <p className="macro-wizard-hint">{fixedSides
        ? "Move or swap pins within each side. Inputs connect on the left and outputs on the right."
        : <>{generated && "Move a row to change the symbol layout. "}Choosing another terminal swaps the two connections.</>}</p>
      {vectors && <p className="macro-wizard-hint">Each bit has its own pin. Renaming a pin keeps its assigned bit.</p>}
      {pins.length > PIN_PAGE_SIZE && <div className="macro-pin-range">
        <label>Pins <select aria-label="Pin range" value={pinPageStart} onChange={event => setPinPageStart(Number(event.target.value))}>
          {Array.from({ length: Math.ceil(pins.length / PIN_PAGE_SIZE) }, (_, i) => i * PIN_PAGE_SIZE).map(start =>
            <option key={start} value={start}>{start + 1}–{Math.min(start + PIN_PAGE_SIZE, pins.length)}</option>)}
        </select> of {pins.length}</label>
        {invalid >= 0 && <button type="button" className="macro-wizard-problem"
          onClick={() => setPinPageStart(Math.floor(invalid / PIN_PAGE_SIZE) * PIN_PAGE_SIZE)}>Check pin {invalid + 1}</button>}
      </div>}
      <div className="macro-wizard-pins" key={pinPageStart}>
      <table aria-label="Pin mapping">
        <thead><tr><th scope="col">#</th><th scope="col">Pin</th><th scope="col">{hdl ? `${hdlNames[hdl]} port` : "Terminal"}</th>{generated && <th scope="col"><span className="macro-wizard-hidden">Order</span></th>}</tr></thead>
        <tbody>{pins.slice(pinPageStart, pinPageStart + PIN_PAGE_SIZE).map((pin, indexOnPage) =>
        {
          const row = pinPageStart + indexOnPage;
          const label = `Pin ${row + 1}`;
          return <tr key={row}>
            <td>{row + 1}</td>
            <td>{generated
              ? <><input aria-label={`${label} name`} value={pin.name} spellCheck={false} aria-invalid={!!pinErrors[row] || undefined}
                aria-describedby={pinErrors[row] ? `${id}-pin-${row}` : undefined} onChange={(event) => rename(row, event.target.value)} />
                {pinErrors[row] && <span id={`${id}-pin-${row}`} className="macro-wizard-problem">{pinErrors[row]}</span>}</>
              : <input aria-label={`${label} name`} value={pin.name} readOnly />}</td>
            <td><select aria-label={`${label} terminal`} value={pin.terminal} onChange={(event) => assign(row, Number(event.target.value))}>
              {terminals.map((terminal, index) => <option key={index} value={index} disabled={fixedSides && inputs[index] !== inputs[pin.terminal]}>
                {index + 1}. {terminal}{inputs && (inputs[index] ? " · in" : " · out")}
              </option>)}
            </select></td>
            {generated && <td className="macro-wizard-order">
              <button type="button" aria-label={`Move ${label.toLowerCase()} up`} disabled={!canMove(row, row - 1)} onClick={() => move(row, -1)}>↑</button>
              <button type="button" aria-label={`Move ${label.toLowerCase()} down`} disabled={!canMove(row, row + 1)} onClick={() => move(row, 1)}>↓</button>
            </td>}
          </tr>;
        })}</tbody>
      </table>
      {!permutation && <p className="macro-wizard-problem" role="alert">Every terminal must be bound to exactly one pin.</p>}
      </div>
      {!source?.schematic && <details className="macro-wizard-excerpt" open>
        <summary>Source declaration</summary>
        <SourceCode language={hdl ?? "spice"} className={hdl ? "macro-hdl" : undefined} aria-label="Source excerpt" tabIndex={0}>{excerpt}</SourceCode>
      </details>}
      <p className="macro-wizard-limit">{source?.schematic ? "Check each pin against the original schematic terminals before saving."
        : "Save the macro to a separate TIARA draft (.tsm) for placement."}</p>
    </>;
  }

  function previewPanel()
  {
    const stale = !!specKey && preview?.key !== specKey;
    return <aside className="macro-wizard-preview" aria-label="Macro symbol preview" aria-busy={stale}>
      {preview?.data ? <div className="model-symbol-preview"><SymbolPreview part={preview.data.part} symbol={preview.data.symbol} native={false} /></div>
        : <div className="macro-wizard-placeholder" />}
      <p className={preview?.error && !stale ? "macro-wizard-problem" : "macro-wizard-hint"} role="status">
        {step === 1 && !pinsValid ? "Choose Next to give each pin a unique label and see the preview."
          : !specKey ? "Fix the problems above to update the preview." : stale ? "Updating preview…" : preview?.error ||
          (shape ? `${shape.device} · ${libraryName(shape)}` : "Generated symbol")}</p>
    </aside>;
  }

  return <Dialog title="New Macro Wizard" className="macro-wizard" busy={busy} error={error} helpAvailable={false} showHelp={false}
    initialFocus=".macro-wizard-browse" submitLabel={web ? "Download…" : step === 2 ? "Save and place…" : "Next"}
    submitDisabled={web ? !addressValid : !stepValid || (step === 2 && (preview?.key !== specKey || !preview.data))}
    actions={back} onSubmit={() => web ? void load({ kind: "web", url }) : step === 2 ? void finish() : navigate((step + 1) as Step)} onCancel={onCancel}>
    <ol className="macro-wizard-steps" aria-label="Wizard steps">
      {STEPS.map((label, index) => <li key={label} aria-current={index === step ? "step" : undefined}>{index + 1}. {label}</li>)}
    </ol>
    <h3 ref={heading} tabIndex={-1} className="macro-wizard-title">{TITLES[step]}</h3>
    <div className="macro-wizard-source">
      {step === 0 && <>
        <button type="button" className="macro-wizard-browse" onClick={() => void load({ kind: "file" })}>Browse…</button>
        <button type="button" disabled={source?.current} onClick={() => void load({ kind: "current" })}>Use current circuit</button>
        <button type="button" aria-expanded={web} aria-controls={web ? `${id}-web` : undefined}
          onClick={() => { setWeb(!web); setAddress(""); setError(""); }}>From web…</button>
      </>}
      <output aria-label="Source file" title={source?.file}>{source?.file ?? "No source selected"}</output>
    </div>
    <div className={step > 0 ? "macro-wizard-body macro-wizard-split" : "macro-wizard-body"}>
      <div className="macro-wizard-page">{step === 0 ? sourcePage() : step === 1 ? shapePage() : pinPage()}</div>
      {step > 0 && previewPanel()}
    </div>
  </Dialog>;
}
