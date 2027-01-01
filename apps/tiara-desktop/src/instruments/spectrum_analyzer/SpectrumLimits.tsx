import { useState } from "react";
import { Rsx } from "../Rsx";
import type { Boundary, SpectrumMask } from "../spectrumTypes";

const draft = (line: Boundary) => ({ enabled: line.enabled, text: line.points.map(p => p.join(" ")).join("\n") });

function parse(line: ReturnType<typeof draft>): Boundary
{
  const points = line.text.split("\n").filter(row => row.trim()).map((row): [number, number] =>
  {
    const pair = row.trim().split(/\s+/).map(Number);
    if (pair.length !== 2 || !pair.every(Number.isFinite)) { throw new Error("Enter frequency and level on each line."); }
    return [pair[0], pair[1]];
  });
  return { enabled: line.enabled, points };
}

export function SpectrumLimits({ mask, unit, apply, clear }: {
  mask: SpectrumMask; unit: string; apply: (mask: SpectrumMask) => void; clear: () => void;
})
{
  const [lines, edit] = useState(() => ({ upper: draft(mask.upper), lower: draft(mask.lower) }));
  const [error, report] = useState("");
  function save()
  {
    try
    {
      const current = { upper: parse(lines.upper), lower: parse(lines.lower) };
      report("");
      apply(current);
    }
    catch (why) { report(String(why)); }
  }
  type LimitCommand = {type: "apply"} | {type: "clear"}
    | {type: "enable"; side: keyof typeof lines; value: boolean}
    | {type: "edit"; side: keyof typeof lines; value: string};
  return <Rsx view="SpectrumLimits" snapshot={{...lines, unit, error}} send={(cmd: LimitCommand) => {
    if (cmd.type === "apply") { return save(); }
    if (cmd.type === "clear") { return clear(); }
    const patch = cmd.type === "enable" ? {enabled: cmd.value} : {text: cmd.value};
    edit({...lines, [cmd.side]: {...lines[cmd.side], ...patch}});
  }} />;
}
