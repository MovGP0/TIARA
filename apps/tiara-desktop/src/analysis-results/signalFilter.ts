export type FilterMethod = "smooth" | "median" | "lowpass" | "highpass";
export interface SignalFilter { method: FilterMethod; input: string; parameter: string }

export function windowFilter(method: FilterMethod)
{
  return method === "smooth" || method === "median";
}

// The comma must belong to this call. A signal such as Smooth(t) is a
// one-argument reference and node names can contain commas in subscripts.
function separator(text: string, start: number)
{
  let depth = 0;
  for (let i = start; i < text.length; i++)
  {
    if (text[i] === "(" || text[i] === "[") { depth++; }
    if (text[i] === ")" || text[i] === "]") { depth--; }
    if (depth < 0) { break; }
    if (text[i] === "," && depth === 0) { return i; }
  }
  return -1;
}

// The formula is the only persisted representation.
export function readFilter(expression: string): SignalFilter | undefined
{
  const text = expression.trim();
  const match = /^(smooth|median|lowpass|highpass)\s*\(/i.exec(text);
  if (!match || !text.endsWith(")")) { return; }
  const comma = separator(text, match[0].length);
  if (comma < 0) { return; }
  return { method: match[1].toLowerCase() as FilterMethod,
    input: text.slice(match[0].length, comma), parameter: text.slice(comma + 1, -1) };
}

function containsFilter(expression: string)
{
  for (const match of expression.matchAll(/\b(?:smooth|median|lowpass|highpass)\s*\(/gi))
  {
    if (separator(expression, match.index + match[0].length) !== -1) { return true; }
  }
  return false;
}

export function filterError(filter: SignalFilter | undefined, transient: boolean, y: string, x?: string)
{
  if (x != null && (containsFilter(x) || containsFilter(y)))
  {
    return "Filters require an ordinary function. Turn off XY Plot or remove the filter.";
  }
  if (!filter)
  {
    return containsFilter(y) ? "Use a single outer filter with an expression and a parameter, such as smooth(In(t),5)." : undefined;
  }
  if (!filter.input.trim()) { return "Enter an expression or select a signal and click Add curve."; }
  if (containsFilter(filter.input)) { return "Apply one filter at a time. Create a separate function for the inner filter."; }
  const value = filter.parameter.trim();
  const number = Number(value);
  if (windowFilter(filter.method))
  {
    if (!/^\+?\d+$/.test(value) || number < 3 || number > 1001 || number % 2 !== 1)
    {
      return "Window size must be an odd number from 3 to 1001 samples.";
    }
  }
  else if (!transient) { return "Low-pass and high-pass filters require a transient analysis."; }
  else if (!/^\+?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?$/i.test(value) || !Number.isFinite(number) || number <= 0)
  {
    return "Enter a positive cutoff in Hz, such as 1000 or 1e3.";
  }
}
