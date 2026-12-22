export interface SymbolFontResource
{
  font: { family: string; firstCharacter: number; glyphs: { code: number; glyph: number }[] };
  bytes: number[];
}
export interface LoadedSymbolFont
{
  readonly cssFamily: string;
  readonly sample: string;
  encode: (source: string) => string;
}
interface FontProvider
{
  read: () => Promise<SymbolFontResource>;
  load: (family: string, bytes: Uint8Array) => Promise<void>;
}

/** A single font resource supplies both glyph validation and the loaded face. */
export class SymbolFontManager
{
  private pending?: Promise<LoadedSymbolFont>;
  private provider: FontProvider;

  constructor(provider: FontProvider)
  {
    this.provider = provider;
  }

  load(): Promise<LoadedSymbolFont>
  {
    if (!this.pending)
    {
      this.pending = this.read().catch((reason) =>
      {
        this.pending = undefined;
        throw reason;
      });
    }
    return this.pending;
  }

  private async read(): Promise<LoadedSymbolFont>
  {
    const resource = await this.provider.read();
    const font = resource?.font;
    const validCode = (code: number) => Number.isInteger(code) && code >= 0 && code <= 0xffff && !(code >= 0xd800 && code <= 0xdfff);
    if (!font || typeof font.family !== "string" || !font.family.trim() || !validCode(font.firstCharacter) ||
      !Array.isArray(font.glyphs) || !font.glyphs.length || font.glyphs.length > 65_536 ||
      font.glyphs.some((entry, index) => !entry || !validCode(entry.code) || !Number.isInteger(entry.glyph) || entry.glyph <= 0 || entry.glyph > 0xffff ||
        (index > 0 && font.glyphs[index - 1].code >= entry.code)) || !font.glyphs.some((entry) => entry.code === font.firstCharacter) ||
      !Array.isArray(resource.bytes) || !resource.bytes.length || resource.bytes.length > 16 * 1024 * 1024 ||
      resource.bytes.some((byte) => !Number.isInteger(byte) || byte < 0 || byte > 255))
    {
      throw new Error("The installed Symbol font resource is invalid.");
    }
    // Copy before the asynchronous font load; a caller cannot replace the mapping.
    const family = font.family;
    const first = font.firstCharacter;
    const codes = new Set(font.glyphs.map((entry) => entry.code));
    const bytes = new Uint8Array(resource.bytes);
    const encode = (source: string): string => [...source].map((character) =>
    {
      const code = character.codePointAt(0)!;
      const mapped = code >= 0x20 && code <= 0xff ? first + code - 0x20 : code;
      if (!codes.has(mapped))
      {
        throw new Error(`Symbol font ${family} has no glyph for U+${code.toString(16).toUpperCase().padStart(4, "0")}.`);
      }
      return String.fromCodePoint(mapped);
    }).join("");
    const sample = [..."Mgj"].every((character) => codes.has(first + character.charCodeAt(0) - 0x20)) ? encode("Mgj") :
      [...codes].map((code) => String.fromCodePoint(code)).join("");
    await this.provider.load("TIARA Symbol", bytes);
    return Object.freeze({ cssFamily: '"TIARA Symbol"', sample, encode });
  }
}
