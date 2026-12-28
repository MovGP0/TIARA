import { useEffect, useState } from "react";
import { partsLibrary } from "../bridge";
import type { Page, Row } from "../parts/types";

const pageSize = 100;

export function PartPicker({ library, selection, onChoose }: {
  library?: string;
  selection?: Row;
  onChoose: (row?: Row) => void;
})
{
  const noun = library ? "shapes" : "footprints";
  const [query, setQuery] = useState("");
  const [offset, setOffset] = useState(0);
  const [page, setPage] = useState<Page>();
  const [error, setError] = useState("");
  useEffect(() =>
  {
    let current = true;
    const timer = window.setTimeout(() =>
    {
      const search = library ? partsLibrary.symbols(query, offset, library)
        : partsLibrary.search(query, offset, true);
      void search.then(result => { if (current) { setPage(result); } })
        .catch(why => { if (current) { setError(String(why)); } });
    }, query ? 150 : 0);
    return () => { current = false; window.clearTimeout(timer); };
  }, [library, query, offset]);

  function reset(next: number)
  {
    setOffset(next);
    setPage(undefined);
    setError("");
    onChoose();
  }

  return <div className="pcw-picker">
    <input type="search" aria-label={"Search " + noun} placeholder={"Search " + noun} maxLength={200}
      value={query} onChange={event => { setQuery(event.target.value); reset(0); }}
      onKeyDown={event => { if (event.key === "Enter") { event.preventDefault(); } }} />
    {error ? <p role="alert">{error}</p> : !page ? <p role="status">Searching…</p>
      : !page.rows.length ? <p>No matching {noun}.</p>
      : <select size={library ? 5 : 3} aria-label={library ? "DDB shapes" : "Session footprints"}
          value={selection?.id ?? ""} onChange={event =>
          {
            const id = Number(event.target.value);
            onChoose(page.rows.find(row => row.id === id));
          }}>
          <option value="" disabled hidden>Choose a result</option>
          {page.rows.map(row => <option key={row.id} value={row.id} disabled={row.unavailable}>
            {library ? row.name : row.library + ":" + row.name}{row.record != null && " · #" + row.record}
          </option>)}
        </select>}
    {page && page.total > pageSize && <div className="pcw-row">
      <button type="button" aria-label={"Previous " + noun} disabled={!offset} onClick={() => reset(offset-pageSize)}>Previous</button>
      <small>{offset+1}–{offset + page.rows.length} of {page.total}</small>
      <button type="button" aria-label={"Next " + noun} disabled={offset + pageSize >= page.total}
        onClick={() => reset(offset+pageSize)}>Next</button>
    </div>}
  </div>;
}
