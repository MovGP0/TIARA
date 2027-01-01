import { Rsx } from "../instruments/Rsx";
import { useId, useState } from "react";
import type { TextEntryRange } from "../insert-text/types";
import { Dialog } from "../shared/Dialog";

export const initialSearch = {
  term: "", replacement: "", backward: false, matchCase: false, words: false, caret: false, selected: false,
};
export type Search = typeof initialSearch;

export function matches(source: string, range: TextEntryRange, search: Search)
{
  const { term, backward, matchCase, selected, words, caret } = search;
  const from = selected ? range.start : caret && !backward ? range.end : 0;
  const to = selected ? range.end : caret && backward ? range.start : source.length;
  const escaped = term.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const pattern = new RegExp(escaped, matchCase ? "gu" : "giu");
  const found: number[] = [];
  if (!term) { return found; }
  pattern.lastIndex = from;
  for (let match = pattern.exec(source); match && match.index + term.length <= to; match = pattern.exec(source))
  {
    if (words && (/[\p{L}\p{N}_]/u.test(source[match.index - 1] ?? "") ||
      /[\p{L}\p{N}_]/u.test(source[pattern.lastIndex] ?? ""))) { continue; }
    found.push(match.index);
  }
  return backward ? found.reverse() : found;
}

export function InterpreterSearch({ initial, replace, terms, replacements, onSubmit, onCancel }: {
  initial: Search; replace: boolean; terms: string[]; replacements: string[];
  onSubmit: (search: Search) => void; onCancel: () => void;
})
{
  const [values, set] = useState(initial);
  const id = useId();
  return <Dialog title={replace ? "Replace" : "Find"} busy={false} error="" showHelp={false}
    helpAvailable={false} onSubmit={() => onSubmit(values)} onCancel={onCancel} submitDisabled={!values.term}>
    <Rsx view="InterpreterSearch" snapshot={{ id, initial, replace, terms, replacements }}
      send={(event: { type: "DraftEvent"; values: Search }) => set(event.values)} />
  </Dialog>;
}
