import { prepareEquationSource } from "./files.ts";

/** AutoWrapMnu changes display only. Keep the same textarea and selection. */
export function memoWrapStyle(enabled: boolean)
{
  return {
    wrap: enabled ? "soft" : "off",
    style: { whiteSpace: enabled ? "pre-wrap" : "pre", overflowX: enabled ? "hidden" : "auto", overflowY: "auto" },
  } as const;
}

function isBreak(character: string): boolean
{
  return character === " " || character === "\t";
}

/** Keep the separator at the end of the preceding line. A quoted phrase
 * or a word wider than the target runs to the next available separator. */
function wrapLine(line: string, columns: number): string
{
  if (line.length <= columns) { return line; }
  let end = line.length;
  while (end && isBreak(line[end - 1])) { end--; }
  let quote = "";
  let start = 0;
  let boundary = 0;
  const parts: string[] = [];
  for (let i = 0; i + 1 < end; i++)
  {
    const character = line[i];
    if (character === '"' || character === "'")
    {
      if (!quote) { quote = character; }
      else if (character === quote) { quote = ""; }
    }
    if (quote) { continue; }
    if (i > start && isBreak(character)) { boundary = i + 1; }
    if (i + 1 - start >= columns && boundary > start)
    {
      parts.push(line.slice(start, boundary));
      start = boundary;
    }
  }
  parts.push(line.slice(start));
  return parts.join("\n");
}

/** FormClose estimates one UTF-16 column count from the first line and
 * applies it to every logical line. TIARA's memo and note storage use LF. */
export function reflowMemo(body: string, width: number, measure: (sample: string) => number): string
{
  if (!body) { return ""; }
  const lines = prepareEquationSource(body).split("\n");
  const sample = lines[0] || "History";
  const measured = measure(sample);
  if (!Number.isFinite(width) || width <= 0 || !Number.isFinite(measured) || measured <= 0)
  {
    throw new Error("Cannot measure the text area or font. Return to Edit or turn off Wrap lines.");
  }
  const columns = Math.max(1, Math.round(width / measured * sample.length));
  return lines.map((line) => wrapLine(line, columns)).join("\n");
}

/** Called only when accepting the dialog. Save As still writes the memo source. */
export function wrapMemoForAcceptance(body: string, textarea: HTMLTextAreaElement): string
{
  if (!body) { return ""; }
  const context = textarea.ownerDocument.createElement("canvas").getContext("2d");
  if (!context) { throw new Error("Cannot measure the memo font. Turn off Wrap lines to continue."); }
  // View hides the edit label. Restore its normal layout for one synchronous
  // measurement without replacing the textarea or taking focus from View.
  const label = textarea.parentElement;
  const hidden = label?.style.display === "none";
  if (hidden) { label.style.display = ""; }
  try
  {
    const style = getComputedStyle(textarea);
    const width = textarea.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
    context.font = style.font || [style.fontStyle, style.fontWeight, style.fontSize, style.fontFamily].join(" ");
    return reflowMemo(body, width, (sample) => context.measureText(sample).width);
  }
  finally
  {
    if (hidden) { label.style.display = "none"; }
  }
}
