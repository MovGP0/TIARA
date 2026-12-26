import type { RFLevelSettings } from "./rfTypes";

const scales: Record<string, number> = { mHz: 1e-3, Hz: 1, kHz: 1e3, MHz: 1e6, GHz: 1e9 };
const header = /^(sn[,;\s]+)?(?:freq(?:uency)?(?:\s*(?:\(Hz\)|Hz))?|Hz)[,;\s]+(?:level|correction|offset|dB)(?:\s*(?:\(dB\)|dB))?$/i;
const numeric = String.raw`[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?`;
const frequency = new RegExp("^(" + numeric + ")\\s*(mHz|Hz|kHz|MHz|GHz)?$");
const correction = new RegExp("^(" + numeric + ")\\s*(?:dB)?$", "i");
const tail = new RegExp("\\s+(" + numeric + "\\s*(?:dB)?)$", "i");

// In addition to delimited CSV, accept the manual's printed layout, e.g.
// "1 1.250 000 00 MHz +3 dB". Keep the decimal groups in the frequency.
function fields(line: string)
{
  if (/[,;\t]/.test(line)) { return line.split(/[,;\t]/).map(s => s.trim()); }
  const last = tail.exec(line);
  if (!last) { return []; }
  const first = line.slice(0, last.index);
  const sn = /^(\d+)\s+(?=[+\d.])/.exec(first);
  return sn ? [sn[1], first.slice(sn[0].length), last[1]] : [first, last[1]];
}

/** RIGOL SN/Freq/Level uses mHz for bare frequencies. Plain pairs use Hz. */
export function readFlatness(text: string): RFLevelSettings["rows"]
{
  const result: RFLevelSettings["rows"] = [];
  let numbered: boolean | undefined;
  let explicitHz = false;
  for (const [index, raw] of text.split(/\r\n?|\n/).entries())
  {
    const line = raw.trim().replaceAll("−", "-");
    if (!line) { continue; }
    const fail = (why: string) => new Error("Flatness line " + (index + 1) + " " + why);
    if (line.length > 512) { throw fail("is too long."); }
    const label = header.exec(line);
    if (numbered === undefined && label)
    {
      numbered = !!label[1];
      explicitHz = /Hz/i.test(line);
      continue;
    }
    const parts = fields(line);
    numbered ??= parts.length === 3;
    if (parts.length !== (numbered ? 3 : 2)) { throw fail("needs frequency and correction in dB."); }
    if (numbered && (!/^\d+$/.test(parts[0]) || Number(parts[0]) !== result.length + 1))
    { throw fail("must start with point " + (result.length + 1) + "."); }
    const input = parts[numbered ? 1 : 0];
    const compact = /^\d*\.\d+(?: +\d+)+ *(?:mHz|Hz|kHz|MHz|GHz)?$/.test(input) ? input.replaceAll(" ", "") : input;
    const hz = frequency.exec(compact);
    const db = correction.exec(parts[numbered ? 2 : 1]);
    if (!hz || !db) { throw fail("needs a frequency and a correction in dB, for example 1 MHz, +3 dB."); }
    const scale = scales[hz[2] ?? (numbered && !explicitHz ? "mHz" : "Hz")];
    const frequencyHz = Number((Number(hz[1]) * scale).toPrecision(15));
    const correctionDb = Number(db[1]);
    if (!(frequencyHz >= 9e3 && frequencyHz <= 1.5e9 && Math.abs(correctionDb) <= 130))
    { throw fail("exceeds 9 kHz–1.5 GHz or ±130 dB."); }
    if (result.length && frequencyHz <= result[result.length - 1].frequencyHz)
    { throw fail("must have a higher frequency than the previous point."); }
    result.push({ frequencyHz, correctionDb });
    if (result.length > 65535) { throw new Error("Use at most 65535 flatness points."); }
  }
  if (!result.length) { throw new Error("The flatness list is empty."); }
  return result;
}
