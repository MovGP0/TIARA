export const EDIT_TOOLS = ["Fraction", "Exponent", "Special character", "Index", "Symbol", "Anchor", "Action link"] as const;
export const SYMBOL_TEMPLATE = "\\s(b)";
export const FRACTION_TEMPLATE = "\\f(n,d)";
export const EXPONENT_TEMPLATE = "\\e(x,2)";
export const INDEX_TEMPLATE = "\\i(a,i)";
export const SPECIAL_CHARACTER_TEMPLATE = "\\o(U,^)";
export const ANCHOR_TEMPLATE = "\\a(Link,http://www.)";

/** Match the Rust entry boundary; tab and line endings are plain text. */
export function textEntryError(body: string): string | undefined
{
  if (new TextEncoder().encode(body).length > 65_536)
  {
    return "Text must contain at most 65,536 UTF-8 bytes.";
  }
  if (/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f-\u009f]/u.test(body))
  {
    return "Text contains an unsupported control character.";
  }
  return undefined;
}
