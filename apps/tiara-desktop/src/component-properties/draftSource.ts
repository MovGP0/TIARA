// Structural model of a draft (.tsm) V/I source value. The frontend only
// splits the SPICE text into kept DC/AC clauses and one editable transient
// function; the native preview validates every number and the final text.

export const draftValueLimit = 256;

export type DraftShape = "pulse" | "sine" | "exp" | "sfam" | "sffm";
export type DraftFieldUnit = "level" | "s" | "Hz" | "°" | "1/s" | "";
export interface DraftField { name: string; unit: DraftFieldUnit; advanced?: boolean; optional?: boolean }

const level = (name: string): DraftField => ({ name, unit: "level" });
const time = (name: string, advanced = false): DraftField => ({ name, unit: "s", advanced });
const modulated = (index: string): DraftField[] => [level("Offset"), level("Amplitude"),
  { name: "Carrier frequency", unit: "Hz" }, { name: index, unit: "" }, { name: "Modulation frequency", unit: "Hz" }];

// `starter` values only fill the fields when the user picks a shape that the
// current value does not contain. They are visible, editable and previewed
// before anything can be accepted; parsed values never receive defaults.
export const draftShapes: Record<DraftShape, { keyword: string; label: string; fields: DraftField[]; starter: string[] }> = {
  pulse: { keyword: "PULSE", label: "Pulse", fields: [level("Low level"), level("High level"), time("Delay", true),
    time("Rise time", true), time("Fall time", true), time("Pulse width"), { name: "Period", unit: "s", optional: true }],
  starter: ["0", "1", "0", "1u", "1u", "0.5m", "1m"] },
  sine: { keyword: "SIN", label: "Sine", fields: [level("Offset"), level("Amplitude"), { name: "Frequency", unit: "Hz" },
    time("Delay", true), { name: "Damping", unit: "1/s", advanced: true }, { name: "Phase", unit: "°", advanced: true }],
  starter: ["0", "1", "1k", "0", "0", "0"] },
  exp: { keyword: "EXP", label: "Exponential", fields: [level("Initial level"), level("Pulsed level"), time("Rise delay"),
    time("Rise time constant"), time("Fall delay"), time("Fall time constant")],
  starter: ["0", "1", "0", "100u", "0.5m", "100u"] },
  sfam: { keyword: "SFAM", label: "AM (SFAM)", fields: modulated("Modulation index"), starter: ["0", "1", "10k", "0.5", "1k"] },
  sffm: { keyword: "SFFM", label: "FM (SFFM)", fields: modulated("Modulation index"), starter: ["0", "1", "10k", "5", "1k"] }
};
const byKeyword = Object.fromEntries(Object.entries(draftShapes).map(([shape, { keyword }]) => [keyword, shape])) as Record<string, DraftShape>;

export type ParsedDraft =
  | { supported: true; before: string; after: string; call: boolean; shape?: DraftShape; args: string[] }
  | { supported: false; reason: string };

const unsupported = (reason: string): ParsedDraft => ({ supported: false, reason });
const forbidden = /[(){}'"=]/;

export function parseDraftValue(value: string): ParsedDraft
{
  const calls = [...value.matchAll(/([A-Za-z_]\w*)\s*\(/g)];
  if (calls.length > 1) { return unsupported("more than one function"); }
  let before = value;
  let after = "";
  let shape: DraftShape | undefined;
  let args: string[] = [];
  if (calls.length === 1)
  {
    const [match, name] = calls[0];
    const at = calls[0].index ?? 0;
    if (at > 0 && !/\s/.test(value[at - 1])) { return unsupported(`text joined to ${name}(…)`); }
    shape = name.toUpperCase() === "SINE" ? "sine" : byKeyword[name.toUpperCase()];
    if (!shape) { return unsupported(`${name}(…) is not a Pulse, Sine, EXP, SFAM or SFFM function`); }
    const open = at + match.length;
    const close = value.indexOf(")", open);
    if (close < 0) { return unsupported(`${name}(…) has no closing parenthesis`); }
    const inner = value.slice(open, close);
    if (/(^|,)\s*,|,\s*$/.test(inner)) { return unsupported(`missing argument in ${name}(…)`); }
    if (forbidden.test(inner)) { return unsupported(`${name}(…) contains expressions`); }
    args = inner.split(/[\s,]+/).filter(Boolean);
    const fields = draftShapes[shape].fields;
    if (args.length > fields.length) { return unsupported(`${name}(…) has ${args.length} arguments; at most ${fields.length} are editable`); }
    args = fields.map((_, index) => args[index] ?? (shape === "sine" && index >= 3 ? "0" : ""));
    before = value.slice(0, at);
    after = value.slice(close + 1);
  }
  if (forbidden.test(before) || forbidden.test(after)) { return unsupported("parentheses, quotes or expressions outside a function"); }
  const seen = new Set<string>();
  const problem = clauseProblem(words(before), true, seen) ?? clauseProblem(words(after), false, seen);
  if (problem) { return unsupported(problem); }
  return { supported: true, before, after, call: calls.length === 1, shape, args };
}

const words = (text: string) => text.trim().split(/\s+/).filter(Boolean);
const isKeyword = (token?: string) => token !== undefined && /^(DC|AC)$/i.test(token);

/** Accepts `[value] [DC value] [AC magnitude [phase]]` in any clause order. */
function clauseProblem(tokens: string[], bareAllowed: boolean, seen: Set<string>): string | undefined
{
  let index = 0;
  if (bareAllowed && tokens.length > 0 && !isKeyword(tokens[0])) { seen.add("DC"); index = 1; }
  while (index < tokens.length)
  {
    const keyword = tokens[index].toUpperCase();
    if (keyword !== "DC" && keyword !== "AC") { return `unrecognized text "${tokens[index]}"`; }
    if (seen.has(keyword)) { return `more than one ${keyword} value`; }
    seen.add(keyword);
    index += 1;
    if (index >= tokens.length || isKeyword(tokens[index])) { return `${keyword} has no value`; }
    index += 1;
    if (keyword === "AC" && index < tokens.length && !isKeyword(tokens[index])) { index += 1; }
  }
  return undefined;
}

const joinText = (...parts: string[]) => parts.map((part) => part.trim()).filter(Boolean).join(" ");

/** The DC/AC text that stays in the value around the edited function. */
export function keptClauses(parsed: ParsedDraft): string
{
  return parsed.supported ? joinText(parsed.before, parsed.after) : "";
}

export function functionText(shape: DraftShape, values: string[]): string
{
  const { keyword, fields } = draftShapes[shape];
  const args = fields.flatMap((field, index) => field.optional && !values[index].trim() ? [] : [values[index].trim()]);
  return `${keyword}(${args.join(" ")})`;
}

/** Replaces only the function segment so kept clauses retain their text and position. */
export function composeDraft(parsed: ParsedDraft, shape: DraftShape | "none", values: string[]): string
{
  const call = shape === "none" ? "" : functionText(shape, values);
  if (!parsed.supported) { return call; }
  if (parsed.call && call) { return `${parsed.before}${call}${parsed.after}`; }
  return parsed.call ? joinText(parsed.before, parsed.after) : joinText(parsed.before, call);
}

const singleValue = /^[^\s(),{}'"=]+$/;
export const fieldIncomplete = (field: DraftField, text: string) => !(field.optional && !text.trim()) && !singleValue.test(text.trim());

export function fieldProblem(shape: DraftShape, values: string[], unit: "V" | "A"): string | undefined
{
  for (const [index, field] of draftShapes[shape].fields.entries())
  {
    const text = values[index].trim();
    const name = fieldLabel(field, unit);
    if (!text && !field.optional) { return `Enter ${name}.`; }
    if (text && !singleValue.test(text)) { return `${name} must be one value without spaces, commas, quotes or parentheses.`; }
  }
  return undefined;
}

export function fieldLabel(field: DraftField, unit: "V" | "A"): string
{
  const shown = field.unit === "level" ? unit : field.unit;
  return `${field.name}${field.optional ? " (optional)" : ""}${shown ? ` [${shown}]` : ""}`;
}

export function draftSummary(value: string): string
{
  const parsed = parseDraftValue(value);
  if (!parsed.supported) { return "Custom text"; }
  return parsed.shape ? draftShapes[parsed.shape].label : "DC/AC only";
}
