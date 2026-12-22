import { selectedMemoText } from "./copy.ts";
import { textEntryError } from "./domain.ts";

/** Match the bounded native reader even when an injected provider supplies text. */
export function prepareEquationSource(source: string): string
{
  const body = source.replace(/\r\n?/g, "\n");
  selectedMemoText(body, { start: 0, end: body.length, direction: "forward" });
  const invalid = textEntryError(body);
  if (invalid)
  {
    throw new Error(invalid);
  }
  return body;
}
