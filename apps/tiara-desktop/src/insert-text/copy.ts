import type { TextEntryRange } from "./types.ts";

/** The memo uses UTF-16 offsets; never copy half of a surrogate pair. */
export function selectedMemoText(body: string, range: TextEntryRange): string
{
  const { start, end } = range;
  if (!Number.isInteger(start) || !Number.isInteger(end) || start < 0 || end < start || end > body.length)
  {
    throw new Error("The text selection is no longer valid.");
  }
  const selected = body.slice(start, end);
  for (const character of selected)
  {
    const point = character.codePointAt(0)!;
    if (point >= 0xd800 && point <= 0xdfff)
    {
      throw new Error("The text selection contains an incomplete Unicode character.");
    }
  }
  return selected;
}
