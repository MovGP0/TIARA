import { useEffect, useState } from "react";
import { Rsx } from "../instruments/Rsx";
import { partsLibrary } from "../bridge";
import type { HttpAction, HttpProfile, HttpView } from "./types";

export function HttpLibrary({ id, profile, reveal, setBusy }: {
  id: number; profile: HttpProfile; setBusy: (busy: boolean) => void; reveal: (id: number) => Promise<void>;
})
{
  const [view,setView] = useState<HttpView | null>(null);
  const [pending,setPending] = useState(true);
  const [error,setError] = useState("");
  const [revision, setRevision] = useState(0);
  useEffect(() =>
  {
    let current = true;
    // Status reads only the native cache. Opening a profile must never connect.
    partsLibrary.http(id, { kind:"status" }).then(result =>
    {
      if (!current) { return; }
      setView(result);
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
      setRevision(value => value + 1);
    }
    catch (why) { setError(String(why)); }
    finally { setBusy(false); setPending(false); }
  }

  return <Rsx<HttpAction | { kind: "clear" }> key={id + ":" + revision} view="HttpLibraryView"
    snapshot={{ profile, view, pending, error }}
    send={action => action.kind === "clear" ? setError("") : void request(action)} />;
}
