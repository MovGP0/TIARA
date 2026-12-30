import { useEffect, useRef, useState } from "react";
import { partsLibrary } from "../bridge";
import { pinCountNote } from "./pinCount";
import type { Detail, Field, FootprintComparison, Page, Row } from "./types";

function Numbers({ label, numbers }: { label: string; numbers: string[] })
{
  if (!numbers.length) { return null; }
  if (numbers.length <= 16) { return <div>{label} · {numbers.join(", ")}</div>; }
  return <details><summary>{label} ({numbers.length})</summary>{numbers.join(", ")}</details>;
}

export function FootprintResult({ result, fields }: { result: FootprintComparison; fields: Field[] })
{
  const { library, name, check } = result;
  const note = pinCountNote(fields, check);
  const external = check.external_pins ?? [];
  const match = external.length ? "PCB pin and pad numbers match" : "Pin and pad numbers match";
  const reserved = check.mapping?.filter(p => p.reserved).map(p => p.number) ?? [];
  const repeated = check.mapping?.filter(p => p.indices.length > 1).map(p => p.number) ?? [];
  return <div role="status" className="pad-result" data-match={!!check.mapping}>
    <strong>{check.mapping ? match : "No complete pin mapping"}</strong>
    <div>{library}:{name}{result.record != null && " · #" + result.record}</div>
    <small>Whole package · {check.pin_numbers} pin numbers · {check.copper_numbers} copper pad numbers</small>
    {note && <div role="note">{note}</div>}
    {!check.pin_numbers && <div>No numbered pins to compare</div>}
    {check.external_pin_error && <div>{check.external_pin_error}</div>}
    <Numbers label="Wire separately off the PCB" numbers={external} />
    <Numbers label="Missing pads" numbers={check.missing} />
    <Numbers label="Extra pads" numbers={check.extra} />
    <Numbers label="Ambiguous pins" numbers={check.ambiguous} />
    <Numbers label="Reserved no-connects" numbers={reserved} />
    <Numbers label="Multiple pads per number" numbers={repeated} />
    <Numbers label="Ignored mechanical or non-copper pads" numbers={check.non_copper} />
    {!!check.unnumbered_pins && <div>Unnumbered pins · {check.unnumbered_pins}</div>}
    {!!check.unnumbered_copper && <div>Ignored unnumbered copper pads · {check.unnumbered_copper}</div>}
    {check.mapping && <small>Verify pin functions, orientation and mechanical fit separately.</small>}
  </div>;
}

export function FootprintPicker({ id, fields, choose, useFilters, setUseFilters, onDismiss }: {
  id: number; fields: Field[]; choose: (row: Row) => void; useFilters: boolean; setUseFilters: (enabled: boolean) => void;
  onDismiss?: () => void;
})
{
  const raw = fields.find(f => f.name === "ki_fp_filters")?.value.trim() ?? "";
  const patterns = raw === "~" || raw.split(/\s+/).includes("*") ? "" : raw;
  const filtered = Boolean(patterns) && useFilters;
  const [query, setQuery] = useState("");
  const [offset, setOffset] = useState(0);
  const [page, setPage] = useState<Page>();
  const [error, setError] = useState("");
  const search = useRef<HTMLInputElement>(null);
  useEffect(() =>
  {
    let active = true;
    setPage(undefined);
    setError("");
    const timer = setTimeout(() =>
    {
      partsLibrary.search(query, offset, true, filtered ? id : undefined).then(
        result => { if (active) { setPage(result); } },
        why => { if (active) { setError(String(why)); } },
      );
    }, 120);
    return () => { active = false; clearTimeout(timer); };
  }, [query, offset, filtered, id]);
  return <div className="pad-picker" onKeyDown={event =>
  {
    if (!onDismiss || event.nativeEvent.isComposing) { return; }
    if (event.key === "Escape") { event.preventDefault(); onDismiss(); return; }
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") { return; }
    const buttons = [...event.currentTarget.querySelectorAll<HTMLButtonElement>(".pad-options button:enabled")];
    const index = buttons.findIndex(button => button === event.target);
    if (index < 0 && event.target !== search.current) { return; }
    event.preventDefault();
    const next = event.key === "ArrowDown" ? index + 1 : index < 0 ? buttons.length - 1 : index - 1;
    (buttons[next] ?? search.current)?.focus();
  }}>
    {patterns && <div className="pad-filter">
      <label><input type="checkbox" checked={filtered} onChange={event => {
        setUseFilters(event.target.checked);
        setOffset(0);
      }} />Use symbol filters</label>
      {filtered && <small>{patterns}</small>}
    </div>}
    <input ref={search} autoFocus={!!onDismiss} type="search" aria-label="Search footprints" placeholder="Search loaded footprints" maxLength={200}
      value={query} onChange={event => { setOffset(0); setQuery(event.target.value); }}
      onKeyDown={event => { if (event.key === "Enter") { event.preventDefault(); } }} />
    {error && <div role="alert">{error}</div>}
    {!page && !error && <small>Searching…</small>}
    {page && (page.total ? <>
      <div className="pad-options">{page.rows.map(row =>
        <button key={row.id} type="button" disabled={row.unavailable} onClick={() => choose(row)}>{row.library}:{row.name}{row.record != null && " · #" + row.record}</button>)}</div>
      {page.total > 100 && <div className="parts-actions">
        <button type="button" disabled={!offset} onClick={() => setOffset(offset - 100)}>Previous footprints</button>
        <span>{offset + 1}–{offset + page.rows.length} of {page.total}</span>
        <button type="button" disabled={offset + 100 >= page.total} onClick={() => setOffset(offset + 100)}>Next footprints</button>
      </div>}
    </> : <p>{filtered ? "No loaded footprints match. Clear the search or turn off symbol filters." : query ? "No matching footprints." : "Open a .pretty folder or a .kicad_mod, .mod or .fpl file, then select this symbol again."}</p>)}
  </div>;
}

export function FootprintCheck({ id, detail, open }: { id: number; detail: Detail; open: (id: number) => void })
{
  const [picking, setPicking] = useState(false);
  const [useFilters, setUseFilters] = useState(true);
  const [candidate, setCandidate] = useState<{ id: number; result: FootprintComparison }>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function compare(footprint: number)
  {
    setPicking(false);
    setCandidate(undefined);
    setBusy(true);
    setError("");
    try { setCandidate({ id: footprint, result: await partsLibrary.compare(id, footprint) }); }
    catch (why) { setError(String(why)); }
    finally { setBusy(false); }
  }
  const { footprint_id, footprint_check, footprint_issue } = detail;
  const result = candidate?.result ?? footprint_check;
  const fields = detail.asset.kind === "symbol" ? detail.asset.data.fields : [];
  return <div className="footprint-check">
    {error && <div role="alert">{error}</div>}
    {busy ? <small>Comparing footprint…</small> : <>
      {candidate && <small>Comparison only · The symbol’s footprint is unchanged.</small>}
      {result ? <FootprintResult result={result} fields={fields} /> : footprint_issue && <p>{footprint_issue}</p>}
      <div className="pad-actions">
        {candidate ? <>
          <button type="button" onClick={() => open(candidate.id)}>View candidate</button>
          <button type="button" onClick={() => setCandidate(undefined)}>Clear comparison</button>
        </> : footprint_id !== null && <button type="button" onClick={() => open(footprint_id)}>View linked footprint</button>}
        <button type="button" aria-expanded={picking} onClick={() => setPicking(!picking)}>{picking ? "Cancel search" : "Compare footprint…"}</button>
      </div>
      {picking && <FootprintPicker id={id} fields={fields} useFilters={useFilters} setUseFilters={setUseFilters} choose={row => void compare(row.id)} />}
    </>}
  </div>;
}
