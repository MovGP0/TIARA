import { source_language, source_spans } from "../wasm.ts";

export type Language = "vhdl" | "verilog" | "spice" | "python";
export type FabricationLanguage = "gerber" | "excellon" | "json";

export function sourceLanguage(key: string, value: string): Language | undefined {
  return source_language(key, value) as Language | undefined;
}

export function* tokens(language: Language | FabricationLanguage, text: string) {
  const spans: [number, number, string][] = JSON.parse(source_spans(language, text));
  let cursor = 0;
  for (const [start, end, kind] of spans) {
    if (start > cursor) yield { value: text.slice(cursor, start) };
    yield { value: text.slice(start, end), kind };
    cursor = end;
  }
  if (cursor < text.length) yield { value: text.slice(cursor) };
}
