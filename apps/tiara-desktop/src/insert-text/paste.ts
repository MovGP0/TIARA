import { selectedMemoText } from "./copy.ts";
import { textEntryError } from "./domain.ts";
import type { TextMemoSnapshot } from "./memo.ts";

/** Validate the complete resulting memo before changing its staged history. */
export function prepareMemoPaste(captured: TextMemoSnapshot, text: string): string
{
  selectedMemoText(captured.body, captured.range);
  const replacement = text.replace(/\r\n?/g, "\n");
  const { start, end } = captured.range;
  const body = captured.body.slice(0, start) + replacement + captured.body.slice(end);
  selectedMemoText(body, { start: 0, end: body.length, direction: "forward" });
  const invalid = textEntryError(body);
  if (invalid)
  {
    throw new Error(invalid);
  }
  return replacement;
}
