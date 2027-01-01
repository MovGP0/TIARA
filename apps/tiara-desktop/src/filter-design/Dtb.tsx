import { Rsx } from "../instruments/Rsx";
import { importFilterDtb } from "../bridge";
import { Magnitude } from "./Response";
import { fromDtb, type DtbFilter } from "./settings";

export async function readDtb(file: File)
{
  if (file.size > 64 * 1024) { throw Error("DTB file exceeds 64 KiB."); }
  const original = Array.from(new Uint8Array(await file.arrayBuffer()));
  return fromDtb(await importFilterDtb(original), original);
}

export function StoredDtb({ filter }: { filter: DtbFilter })
{
  const { description, order, gain, sections, encoding, points } = filter;
  const edges = points.filter(({ hz }) => filter.edges.includes(hz));
  return <Rsx view="StoredDtb" snapshot={{ description, order, gain, sections, encoding }}
    slots={{ magnitude: <Magnitude spec={filter} preview={{ points, edges }} /> }} />;
}
