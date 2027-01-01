import { useEffect, useState } from "react";
import { partsLibrary } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import type { Page, Row } from "../parts/types";

type SearchQuery = { type: "SearchQuery"; query: string; offset: number };
type ChooseEvent = { type: "ChooseEvent"; index: number | null };

export function PartPicker({ library, selection, onChoose }: {
  library?: string;
  selection?: Row;
  onChoose: (row?: Row) => void;
})
{
  const [request, setRequest] = useState<SearchQuery>({ type: "SearchQuery", query: "", offset: 0 });
  const [response, setResponse] = useState<{ page?: Page; error?: string }>({});
  useEffect(() =>
  {
    let current = true;
    const { query, offset } = request;
    const timer = window.setTimeout(() =>
    {
      const search = library ? partsLibrary.symbols(query, offset, library)
        : partsLibrary.search(query, offset, true);
      void search.then(page => { if (current) { setResponse({ page }); } })
        .catch(why => { if (current) { setResponse({ error: String(why) }); } });
    }, query ? 150 : 0);
    return () => { current = false; window.clearTimeout(timer); };
  }, [library, request]);

  function send(message: SearchQuery | ChooseEvent)
  {
    if (message.type === "ChooseEvent") {
      onChoose(message.index === null ? undefined : response.page?.rows[message.index]);
      return;
    }
    setResponse({});
    setRequest(message);
    onChoose();
  }

  return <Rsx view="PartPicker" snapshot={{ library, selected: selection?.id, ...response }} send={send} />;
}
