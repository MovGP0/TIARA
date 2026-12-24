import type { ErcFinding, NetlistSelection } from "./types.ts";

export interface LocatedFinding extends ErcFinding {
  targets: (NetlistSelection & { line: number; column: number })[];
}

/** Validate byte offsets and index the draft once, including CRLF and bare CR. */
export function locateFindings(source: string, findings?: ErcFinding[]): LocatedFinding[]
{
  const invalid = () => { throw new Error("The ERC result contains invalid source locations."); };
  if (!Array.isArray(findings)) { return invalid(); }
  const bytes = new TextEncoder().encode(source);
  const decoder = new TextDecoder();
  const lines = [0];
  for (let i = 0; i < bytes.length; i++)
  {
    if (bytes[i] === 13 && bytes[i + 1] === 10) { i++; }
    if (bytes[i] === 10 || bytes[i] === 13) { lines.push(i + 1); }
  }
  return findings.map(finding =>
  {
    if (!finding || !["warning", "error"].includes(finding.severity) || typeof finding.message !== "string"
      || !finding.message || !Array.isArray(finding.targets) || !finding.targets.length) { return invalid(); }
    const targets = finding.targets.map(({ start, end }) =>
    {
      if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) || start < 0 || end <= start || end > bytes.length
        || !/^[a-zA-Z0-9_.:$-]+$/.test(decoder.decode(bytes.subarray(start, end)))) { return invalid(); }
      let low = 0; let high = lines.length;
      while (low + 1 < high)
      {
        const mid = Math.floor((low + high) / 2);
        if (lines[mid] <= start) { low = mid; } else { high = mid; }
      }
      const column = Array.from(decoder.decode(bytes.subarray(lines[low], start))).length + 1;
      return { start, end, line: low + 1, column };
    });
    return { ...finding, targets };
  });
}

export function ercSummary(findings: LocatedFinding[]): string
{
  const errors = findings.filter(row => row.severity === "error").length;
  const warnings = findings.length - errors;
  return "Electrical rules check complete: " + errors + (errors === 1 ? " error, " : " errors, ")
    + warnings + (warnings === 1 ? " warning" : " warnings");
}
