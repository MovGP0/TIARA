import { SymbolAlphabet } from "../wasm.ts";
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
    const alphabet = new SymbolAlphabet(JSON.stringify(resource?.font ?? null));
    const data = resource.bytes;
    if (!Array.isArray(data) || !data.length || data.length > 16 * 1024 * 1024 ||
        data.some(byte => !Number.isInteger(byte) || byte < 0 || byte > 255)) {
      throw new Error("The installed Symbol font resource is invalid.");
    }
    await this.provider.load("TIARA Symbol", new Uint8Array(data));
    return Object.freeze({ cssFamily: '"TIARA Symbol"', sample: alphabet.sample(),
      encode: (source: string) => alphabet.encode(source) });
  }
}
