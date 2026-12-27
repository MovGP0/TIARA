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
    <label>Search for<input list={id + "-terms"} value={values.term}
      onChange={event => set({ ...values, term: event.target.value })} /></label>
    <datalist id={id + "-terms"}>{terms.map(term => <option key={term} value={term} />)}</datalist>
    {replace && <><label>Replace with<input list={id + "-values"} value={values.replacement}
      onChange={event => set({ ...values, replacement: event.target.value })} /></label>
      <datalist id={id + "-values"}>{replacements.map(value => <option key={value} value={value} />)}</datalist></>}
    <label>Direction<select value={values.backward ? "backward" : "forward"}
      onChange={event => set({ ...values, backward: event.target.value === "backward" })}>
      <option value="forward">Forward</option><option value="backward">Backward</option>
    </select></label>
    {([["matchCase", "Match case"], ["words", "Whole words only"], ["caret", "Search from caret"],
      ["selected", "Selected text only"]] as const).map(([key, label]) => <label key={key} className="check">
      <input type="checkbox" checked={values[key]} onChange={event => set({ ...values, [key]: event.target.checked })} />
      {label}</label>)}
  </Dialog>;
}
