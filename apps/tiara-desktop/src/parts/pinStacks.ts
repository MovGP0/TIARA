import type { Pin } from "./types";

// Keep these checks in sync with tiara-parts' stack_conflict. The importer
// preserves visibility, including visible power inputs that require wiring.
const stackRoles = new Set(["passive", "input", "output", "bidirectional",
  "tri_state", "open_collector", "open_emitter", "power_in", "power_out"]);

function conflict(pin: Pin, pad: Pin)
{
  const named = pin.name.trim() !== "" && pin.name !== "~";
  if (pin.electrical === "no_connect" || pad.electrical === "no_connect") { return "no-connect pads must stay separate"; }
  if (pin.name !== pad.name || (!named && !(pad.hidden && pin.electrical === "passive"))) { return "pin names differ or are missing"; }
  if (pin.angle !== pad.angle) { return "lead directions differ"; }
  if (pad.hidden && pad.electrical === "passive" && named) { return; }
  if (pin.electrical !== pad.electrical || !stackRoles.has(pin.electrical) || (pad.hidden && pad.electrical === "power_in"))
  {
    return "electrical roles differ or cannot be stacked";
  }
  if (pin.shape !== pad.shape || pin.length_nm !== pad.length_nm) { return "lead shapes or lengths differ"; }
  if (pin.functions?.length || pad.functions?.length) { return "pins with selectable functions require separate leads"; }
}

// Each key is the first visible lead at one endpoint. Its group includes
// that lead, the other visible pads, then any hidden companions.
export function pinStacks(pins: Pin[])
{
  const anchors = new Map<string, Pin>();
  const stacks = new Map<Pin, Pin[]>();
  for (const hidden of [false,true])
  {
    for (const pad of pins)
    {
      if (pad.hidden !== hidden) { continue; }
      const key = pad.position_nm.join(",");
      const anchor = anchors.get(key);
      if (!anchor)
      {
        if (hidden) { return { stacks:null, error:`Hidden pad ${pad.number} has no visible lead.` }; }
        anchors.set(key,pad);
        stacks.set(pad,[pad]);
        continue;
      }
      const reason = conflict(anchor,pad);
      if (reason)
      {
        const pair = hidden ? `Hidden pad ${pad.number} overlaps pad ${anchor.number}` :
          `Pads ${anchor.number} and ${pad.number} overlap`;
        return { stacks:null, error:`${pair} but ${reason}.` };
      }
      stacks.get(anchor)?.push(pad);
    }
  }
  return { stacks, error:undefined };
}
