import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { partsLibrary } from "../bridge";
import { Rsx } from "../instruments/Rsx";
import { pinCountNote } from "./pinCount";
import type { Detail, Field, FootprintComparison, Page, Row } from "./types";

export function FootprintResult({ result, fields }: { result: FootprintComparison; fields: Field[] })
{
  return <Rsx view="FootprintResultView" snapshot={{ ...result, note: pinCountNote(fields, result.check) }} />;
}

type SearchQuery = { query: string; offset: number; filtered: boolean };
type SearchResponse = { request: SearchQuery; page?: Page; error?: string };
type PickerCommand = { type: "SearchQuery"; value: SearchQuery }
  | { type: "ChooseCommand"; value: number } | { type: "FilterCommand"; value: boolean };

export function FootprintPicker({ id, fields, choose, useFilters, setUseFilters, onDismiss }: {
  id: number; fields: Field[]; choose: (row: Row) => void; useFilters: boolean; setUseFilters: (enabled: boolean) => void;
  onDismiss?: () => void;
})
{
  const [request, setRequest] = useState<SearchQuery>();
  const [response, setResponse] = useState<SearchResponse>();
  const root = useRef<HTMLDivElement>(null);
  const autofocus = !!onDismiss;
  useLayoutEffect(() => {
    const host = root.current;
    if (!host || !autofocus) { return; }
    const observer = new MutationObserver(focus);
    function focus() {
      const field = host?.querySelector<HTMLInputElement>("input[type=search]");
      if (field) { observer.disconnect(); field.focus(); }
    }
    observer.observe(host, { subtree: true, childList: true });
    focus();
    return () => observer.disconnect();
  }, [autofocus, id]);

  useEffect(() => {
    if (!request) { return; }
    let active = true;
    setResponse(undefined);
    const timer = setTimeout(() => {
      void partsLibrary.search(request.query, request.offset, true, request.filtered ? id : undefined).then(
        page => { if (active) { setResponse({ request, page }); } },
        why => { if (active) { setResponse({ request, error: String(why) }); } },
      );
    }, 120);
    return () => { active = false; clearTimeout(timer); };
  }, [request, id]);

  function send(command: PickerCommand) {
    switch (command.type) {
      case "SearchQuery": setRequest(command.value); break;
      case "FilterCommand": setUseFilters(command.value); break;
      case "ChooseCommand": {
        const row = response?.page?.rows.find(item => item.id === command.value);
        if (row && !row.unavailable) { choose(row); }
      }
    }
  }

  return <div ref={root} className="pad-picker" onKeyDown={event => {
    if (!onDismiss || event.nativeEvent.isComposing) { return; }
    if (event.key === "Escape") { event.preventDefault(); onDismiss(); return; }
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") { return; }
    const search = event.currentTarget.querySelector<HTMLInputElement>("input[type=search]");
    const buttons = [...event.currentTarget.querySelectorAll<HTMLButtonElement>(".pad-options button:enabled")];
    const index = buttons.findIndex(button => button === event.target);
    if (index < 0 && event.target !== search) { return; }
    event.preventDefault();
    const next = event.key === "ArrowDown" ? index + 1 : index < 0 ? buttons.length - 1 : index - 1;
    (buttons[next] ?? search)?.focus();
  }}>
    <Rsx key={id} view="FootprintPickerView" send={send} snapshot={{
      patterns: fields.find(f => f.name === "ki_fp_filters")?.value, enabled: useFilters, response,
    }} />
  </div>;
}

type ComparisonCommand = { OpenCommand: number } | "ClearCommand";

export function FootprintCheck({ id, detail, open }: { id: number; detail: Detail; open: (id: number) => void })
{
  const [useFilters, setUseFilters] = useState(true);
  const [candidate, setCandidate] = useState<{ id: number; result: FootprintComparison }>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const latest = useRef(0);
  const [request, setRequest] = useState(0);
  async function compare(footprint: number)
  {
    const current = ++latest.current;
    setRequest(current);
    setCandidate(undefined); setBusy(true); setError("");
    try {
      const result = await partsLibrary.compare(id, footprint);
      if (current === latest.current) { setCandidate({ id: footprint, result }); }
    }
    catch (why) { if (current === latest.current) { setError(String(why)); } }
    finally { if (current === latest.current) { setBusy(false); } }
  }
  const result = candidate?.result ?? detail.footprint_check;
  const fields = detail.asset.kind === "symbol" ? detail.asset.data.fields : [];
  // A new comparison closes the picker even if the native promise settles
  // before the busy frame is painted. Keep the candidate and mapping together.
  return <Rsx<ComparisonCommand> key={id + ":" + request} view="FootprintCheckView"
    send={command => command === "ClearCommand" ? setCandidate(undefined) : open(command.OpenCommand)}
    snapshot={{ linked: detail.footprint_id, candidate: candidate?.id,
      result: result && { ...result, note: pinCountNote(fields, result.check) },
      issue: detail.footprint_issue, busy, error }}
    slots={{
      picker: <FootprintPicker id={id} fields={fields} useFilters={useFilters} setUseFilters={setUseFilters}
        choose={row => void compare(row.id)} />,
    }} />;
}
