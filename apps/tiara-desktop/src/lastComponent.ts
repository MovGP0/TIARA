import type { Tool } from "./types";

export interface LastComponentChoice { owner: string; tool: Tool; name: string }

export function currentLastComponent(choice: LastComponentChoice, owner: string | undefined): LastComponentChoice
{
  if (!owner || choice.owner !== owner)
  {
    throw new Error("The circuit or scope changed. Select Last Component again.");
  }
  return choice;
}
