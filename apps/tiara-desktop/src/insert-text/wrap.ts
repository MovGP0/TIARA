import { reflow_memo } from "../wasm.ts";
import { prepareEquationSource } from "./files.ts";

/** AutoWrapMnu changes display only. Keep the same textarea and selection. */
export function memoWrapStyle(enabled: boolean)
{
  return {
    wrap: enabled ? "soft" : "off",
    style: { whiteSpace: enabled ? "pre-wrap" : "pre", overflowX: enabled ? "hidden" : "auto", overflowY: "auto" },
  } as const;
}

export function reflowMemo(body: string, width: number, measure: (sample: string) => number): string {
  return reflow_memo(prepareEquationSource(body), width, measure);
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
