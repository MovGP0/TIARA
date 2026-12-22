import { useLayoutEffect, useRef } from "react";
import type { ReactNode } from "react";
import "./panel.css";

/** Shared chassis for TIARA instruments. Device controls live inside it. */
export function InstrumentPanel({ label, name, model, closeLabel, onClose, children, focusRequest, dismissOnEscape }: {
  label: string; name: string; model: string; closeLabel: string; onClose: () => void; children: ReactNode;
  focusRequest?: object; dismissOnEscape?: boolean;
})
{
  const panel = useRef<HTMLElement>(null);
  useLayoutEffect(() =>
  {
    if (focusRequest) { panel.current?.focus({ preventScroll: true }); }
  }, [focusRequest]);
  return <section ref={panel} tabIndex={-1} className="vi-panel" aria-label={label} onKeyDown={event =>
  {
    if (event.target === event.currentTarget)
    {
      if (dismissOnEscape && event.key === "Escape") { event.preventDefault(); event.stopPropagation(); onClose(); }
      return;
    }
    if (!event.ctrlKey && !event.metaKey && !event.altKey) { event.stopPropagation(); }
  }}>
    <header>
      <strong>{name}</strong><span>{model}</span>
      <button type="button" aria-label={closeLabel} title="Close meter" onClick={onClose}>×</button>
    </header>
    {children}
  </section>;
}

/** Schematic connections are read-only. Editable leads use Connector. */
export function FixedLeads({ connected, positive = "HI", common = "LO" }: {
  connected: boolean; positive?: string; common?: string;
})
{
  return <div className="vi-leads" aria-label="Schematic terminals">
    <span data-channel="positive" data-connected={connected}>{positive}</span>
    <span data-channel="common" data-connected={connected}>{common}</span>
  </div>;
}
