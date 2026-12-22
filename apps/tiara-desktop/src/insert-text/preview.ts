import { equationProbes } from "../formatted-text/probes.ts";
import type { EquationText } from "../formatted-text/types.ts";

/** Recheck entry ownership after the asynchronous font load before showing it. */
export async function prepareTextPreview(
  read: () => Promise<EquationText>,
  load: (content: EquationText) => Promise<unknown>,
): Promise<EquationText>
{
  const content = await read();
  if (equationProbes(content).some((probe) => probe.font === "Symbol"))
  {
    await load(content);
    const current = await read();
    if (JSON.stringify(current) !== JSON.stringify(content))
    {
      throw new Error("The formatted text source changed. Repeat the command.");
    }
    return current;
  }
  return content;
}
