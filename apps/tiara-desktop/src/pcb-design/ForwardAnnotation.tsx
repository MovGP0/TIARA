import type { ReactNode } from "react";
import { Dialog } from "../shared/Dialog";
import { xy } from "./geometry";
import type { DesignProps, ForwardSummary } from "./types";
import "./annotation.css";

function Changes({ title, rows }: { title: string; rows: ReactNode[] })
{
  if (!rows.length) { return null; }
  return <section><h3>{title}<span>{rows.length}</span></h3>
    <ul>{rows.map((row, i) => <li key={i}>{row}</li>)}</ul>
  </section>;
}

export function ForwardAnnotation({ summary: s, busy, error, send }: Pick<DesignProps, "busy" | "error" | "send"> & { summary: ForwardSummary })
{
  const removed = [[s.removed.length, "component"], [s.removedTracks.length, "track"], [s.removedRules.length, "net rule"]]
    .filter(([count]) => count).map(([count, noun]) => count + " " + noun + (count === 1 ? "" : "s"));
  return <Dialog title="Update PCB from schematic" className="pcb-sync" busy={busy} error={error}
    showHelp={false} helpAvailable={false} submitLabel="Open updated copy" cancelLabel="Discard"
    initialFocus="footer button" onCancel={() => void send({ kind: "discardForward" })}
    onSubmit={() => void send({ kind: "applyForward" })}>
    <strong>{s.name}</strong>
    <p>Review the changes from the active schematic. Save the updated board under a new name to keep the original.</p>
    {!!removed.length && <p className="pcb-sync-warning">The updated copy removes {new Intl.ListFormat("en").format(removed)}. Review the affected nets before routing.</p>}
    <Changes title="Tracks to remove" rows={s.removedCopper.map((t, i) =>
      <><b>#{s.removedTracks[i] + 1} · {t.net}</b> {t.layer} · {t.width} mm · {xy(t.start)} → {xy(t.end)}</>)} />
    <Changes title="Net rules to remove" rows={s.removedRules} />
    <Changes title="Components to remove" rows={s.removed} />
    <Changes title="New components to place" rows={s.added} />
    <Changes title="Footprints to replace" rows={s.footprints.map(f =>
      <><b>{f.reference}</b> {f.before === f.after ? f.before + " · changed pad set" : f.before + " → " + f.after}</>)} />
    <Changes title="Values" rows={s.values.map(f => <><b>{f.reference}</b> {f.before} → {f.after}</>)} />
    <Changes title="Renamed nets" rows={s.renamedNets.map(n => <>{n.before} → {n.after}</>)} />
    <Changes title="Pad connections" rows={s.pads.map(p =>
      <><b>{p.reference}.{p.number}</b> {p.before ?? "Unconnected"} → {p.after ?? "Unconnected"}</>)} />
  </Dialog>;
}
