import { prepareEquationSource } from "./files.ts";

export interface Autoformat
{
  enabled: boolean;
  rules: { source: string; target: string }[];
}

const key = "tiara.equation.autoformat.v1";

export function readAutoformat(): Autoformat
{
  let stored: string | null;
  try { stored = window.localStorage.getItem(key); }
  catch { return { enabled: true, rules: [] }; }
  if (!stored) { return { enabled: true, rules: [] }; }
  const value = JSON.parse(stored);
  if (typeof value?.enabled !== "boolean" || !Array.isArray(value.rules) ||
    !value.rules.every((row: Autoformat["rules"][number]) => typeof row?.source === "string" && typeof row.target === "string"))
  {
    throw new Error("Cannot read the saved equation replacement rules.");
  }
  return value;
}

export function saveAutoformat({ enabled, rules }: Autoformat)
{
  window.localStorage.setItem(key, JSON.stringify({ enabled, rules: rules.filter(row => row.source.length > 0) }));
}

/** Use each original character only once. Replacement text may contain TEQ
 * commands and must never be treated as another match in the same pass. */
export function formatResult(source: string, preferences: Autoformat = readAutoformat()): string
{
  if (!preferences.enabled || !preferences.rules.length) { return source; }
  const rules = preferences.rules.filter(rule => rule.source.length > 0);
  let result = "";
  for (let at = 0; at < source.length; )
  {
    const rule = rules.find(item => source.startsWith(item.source, at));
    result += rule ? rule.target : source[at];
    at += rule?.source.length ?? 1;
    if (result.length > 65_536) { throw new Error("Autoformat would exceed the equation size limit."); }
  }
  return prepareEquationSource(result);
}
