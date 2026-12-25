import { useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { DeviceLog, useUnit } from "../DeviceContext";
import "./panel.css";

/** Shared chassis for TIARA instruments. Device controls live inside it. */
export function InstrumentPanel({ label, name, model, closeLabel, onClose, children, focusRequest, dismissOnEscape, collapsible }: {
  label: string; name: string; model: string; closeLabel: string; onClose: () => void; children: ReactNode;
  focusRequest?: object; dismissOnEscape?: boolean; collapsible?: boolean;
})
{
  const panel = useRef<HTMLElement>(null);
  const unit = useUnit();
  const reference = unit && unit.part.label !== name ? unit.part.label : "";
  const [collapsed, collapse] = useState(false);
  useLayoutEffect(() =>
  {
    if (focusRequest) { collapse(false); panel.current?.focus({ preventScroll: true }); }
  }, [focusRequest]);
  const action = (collapsed ? "Restore " : "Minimize ") + name.toLowerCase();
  return <section ref={panel} tabIndex={-1} className="vi-panel" data-collapsed={collapsible && collapsed}
    aria-label={reference ? reference + " · " + label : label} onKeyDown={event =>
  {
    if (event.target === event.currentTarget)
    {
      if (dismissOnEscape && event.key === "Escape") { event.preventDefault(); event.stopPropagation(); onClose(); }
      return;
    }
    if (!event.ctrlKey && !event.metaKey && !event.altKey) { event.stopPropagation(); }
  }}>
    <header>
      <strong>{reference && reference + " · "}{name}</strong><span>{model}</span>
      {collapsible && <button type="button" aria-label={action} title={action} aria-expanded={!collapsed}
        onClick={() => collapse(!collapsed)}>{collapsed ? "□" : "−"}</button>}
      <button type="button" aria-label={closeLabel} title={closeLabel} onClick={onClose}>×</button>
    </header>
    <DeviceLog />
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
