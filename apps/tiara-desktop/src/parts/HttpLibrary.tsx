import { useEffect, useState } from "react";
import { partsLibrary } from "../bridge";
import type { HttpAction, HttpProfile, HttpView } from "./types";

export function HttpLibrary({ id, profile, reveal, setBusy }: {
  id: number; profile: HttpProfile; setBusy: (busy: boolean) => void; reveal: (id: number) => Promise<void>;
})
{
  const [view,setView] = useState<HttpView | null>(null);
  const [pending,setPending] = useState(true);
  const [error,setError] = useState("");
  const [query,setQuery] = useState("");
  const [selection,setSelection] = useState("");
  const [category,setCategory] = useState("");
  useEffect(() =>
  {
    let current = true;
    // Status reads only the native cache. Opening a profile must never connect.
    partsLibrary.http(id, { kind:"status" }).then(result =>
    {
      if (!current) { return; }
      setView(result);
      setCategory(result?.category ?? result?.categories[0]?.id ?? "");
    }).catch(why => { if (current) { setError(String(why)); } })
      .finally(() => { if (current) { setPending(false); } });
    return () => { current = false; };
  },[id]);

  async function request(action: HttpAction)
  {
    setBusy(true); setPending(true); setError("");
    try
    {
      const result = await partsLibrary.http(id,action);
      if (result?.imported != null) { await reveal(result.imported); return; }
      setView(result);
      setCategory(result?.category ?? result?.categories[0]?.id ?? "");
      setQuery(""); setSelection("");
    }
    catch (why) { setError(String(why)); }
    finally { setBusy(false); setPending(false); }
  }

  const group = view?.categories.find(c => c.id === category);
  const loaded = view?.category === category;
  const terms = query.toLowerCase().split(/\s+/);
  const matches = loaded ? view.parts.filter(p =>
  {
    const text = [p.name,p.id,p.description,...p.fields.map(f => f.value)].join("\n").toLowerCase();
    return terms.every(t => text.includes(t));
  }) : [];
  const visible = matches.slice(0,200);
  const selected = visible.find(item => item.id === selection) ?? visible[0];
  return <fieldset className="http-library" disabled={pending}>
    <legend>KiCad HTTP library · REST v1</legend>
    {view ? <>
      <div className="parts-actions"><span>Connected to <strong>{profile.origin}</strong></span>
        <button type="button" onClick={() => void request({kind:"disconnect"})}>Disconnect</button>
      </div>
      {group ? <>
        <div className="http-choice">
          <label>Category<select value={category} onChange={event => {
            setCategory(event.target.value); setSelection(""); setQuery(""); setError("");
          }}>{view.categories.map(c => <option value={c.id} key={c.id}>{c.name}</option>)}</select></label>
          <button type="button" onClick={() => void request({kind:"category",category})}>Browse parts</button>
        </div>
        {group.description && <small>{group.description}</small>}
        {loaded && <>
          <input type="search" aria-label="Filter HTTP parts" placeholder="Filter by part, ID or property" value={query} onChange={e => setQuery(e.target.value)} />
          {matches.length > visible.length && <small>First 200 of {matches.length} matches. Refine the filter to see more.</small>}
          {selected ? <>
            <div className="http-choice">
              <label>Part<select value={selected.id} onChange={e => setSelection(e.target.value)}>
                {visible.map(p => <option key={p.id} value={p.id}>{p.name === p.id ? p.name : p.name + " · " + p.id}</option>)}
              </select></label>
              <button type="button" className="primary" onClick={() => void request({kind:"import",category,part:selected.id})}>Import part</button>
            </div>
            {selected.description && <p>{selected.description}</p>}
            <dl>{selected.fields.map(f => <div key={f.name}><dt>{f.name}</dt><dd>{f.value}</dd></div>)}</dl>
            <small>Load the referenced symbol library before importing.</small>
          </> : <p>No matching parts.</p>}
        </>}
      </> : <p>No categories available.</p>}
    </> : <>
      {profile.description && <p>{profile.description}</p>}
      <strong>{profile.origin}</strong>
      <small>Category cache {profile.categories_seconds} s · Part list cache {profile.parts_seconds} s</small>
      <p>This profile is offline. Confirm the server address to connect using the token in this profile. Access lasts until you disconnect or quit TIARA.</p>
      <button type="button" className="primary" onClick={() => void request({kind:"connect"})}>Connect to library…</button>
    </>}
    {pending && <p role="status">Loading…</p>}
    {error && <p role="alert">{error}</p>}
  </fieldset>;
}
