import type { RFPoint } from "./rfTypes";

const number = String.raw`([+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?)`;
const gap = String.raw`\s*(?:[,;\t]|\s)\s*`;
const row = new RegExp("^" + number + "\\s*(Hz|kHz|MHz|GHz)" + gap + number + "\\s*dBm" + gap + number + "\\s*(ms|s)$", "i");
const scales: Record<string, number> = { hz: 1, khz: 1e3, mhz: 1e6, ghz: 1e9 };

// Rows may include a one-based serial number. Units are compulsory so a
// frequency or dwell cannot silently move by three orders of magnitude.
export function readRFList(text: string): RFPoint[]
{
  const result: RFPoint[] = [];
  let header = false;
  for (const [index, raw] of text.split(/\r\n?|\n/).entries())
  {
    let line = raw.trim().replaceAll("−", "-");
    if (!line) { continue; }
    if (!header && !result.length && /^(?:sn[,;\s]+)?freq(?:uency)?[,;\s]+level[,;\s]+(?:time|dwell)$/i.test(line))
    {
      header = true;
      continue;
    }
    const serial = /^(\d+)(?:\s*[,;\t]\s*|\s+)(?=[+-]?[\d.])/.exec(line);
    if (serial)
    {
      if (Number(serial[1]) !== result.length + 1) { throw new Error("Check the point number on line " + (index + 1) + "."); }
      line = line.slice(serial[0].length);
    }
    const match = row.exec(line);
    if (!match) { throw new Error("Line " + (index + 1) + " needs frequency, dBm and dwell with units."); }
    const frequencyHz = Number(match[1]) * scales[match[2].toLowerCase()];
    const levelDbm = Number(match[3]);
    const dwellSeconds = Number(match[4]) / (match[5].toLowerCase() === "ms" ? 1000 : 1);
    if (!(frequencyHz >= 9e3 && frequencyHz <= 1.5e9 && levelDbm >= -110 && levelDbm <= 20 && dwellSeconds >= 0.02 && dwellSeconds <= 100))
    { throw new Error("Line " + (index + 1) + " exceeds 9 kHz–1.5 GHz, −110 to +20 dBm or 20 ms–100 s."); }
    result.push({ frequencyHz, levelDbm, dwellSeconds });
    if (result.length > 65535) { throw new Error("A sweep list can contain up to 65535 points."); }
  }
  if (!result.length) { throw new Error("The sweep list is empty."); }
  return result;
}
