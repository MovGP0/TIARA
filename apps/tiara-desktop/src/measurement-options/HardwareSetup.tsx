import { useEffect, useId, useRef } from "react";
import { serviceNames } from "./services";
import type { HardwareAction, HardwareInfo } from "./types";

interface Props
{
  info: HardwareInfo;
  selected: string;
  busy: boolean;
  disabling: boolean;
  onSelect: (id: string) => void;
  onAction: (action: HardwareAction) => void;
}

function Services({ services }: Pick<HardwareInfo, "services">)
{
  const groups = new Map<string, string[]>();
  for (const { command, unavailable } of services)
  {
    const reason = unavailable ?? "Provider available. TIARA has no live measurement handler yet.";
    const name = serviceNames[command] ?? command;
    const items = groups.get(reason);
    if (items) { items.push(name); }
    else { groups.set(reason, [name]); }
  }

  return <div className="measurement-services">
    <strong>Real-time services</strong>
    {groups.size ? <ul aria-label="Real-time services">
      {[...groups].map(([reason, names]) => <li key={reason}><span>{names.join(", ")}</span><p>{reason}</p></li>)}
    </ul> : <p>No real-time services reported.</p>}
  </div>;
}

export function HardwareSetup({ info, selected, busy, disabling, onSelect, onAction }: Props)
{
  const id = useId();
  const chooser = useRef<HTMLSelectElement>(null);
  const refresh = useRef<HTMLButtonElement>(null);
  const { owner, devices, session, notice, services } = info;
  const device = devices.find(item => item.id === selected);
  const canReserve = !disabling && !session && !!device && !device.unavailable;

  useEffect(() =>
  {
    if (!busy)
    {
      const field = chooser.current;
      if (field && !field.disabled) { field.focus(); }
      else { refresh.current?.focus(); }
    }
  }, [busy, info]);

  return <section className="measurement-hardware" aria-label="Hardware setup">
    <div className="hardware-heading">
      <h3>Hardware setup</h3>
      <output aria-label="Reservation">{session ? "Reserved for this schematic" : "Not reserved"}</output>
    </div>
    {session && info.testcard?.active &&
      <output aria-label="Active testcard" className="active-testcard">Testcard · {info.testcard.active.name}</output>}
    <div className="hardware-picker">
      <label htmlFor={id}>USB device</label>
      <select id={id} ref={chooser} disabled={!!session || !devices.length} value={selected}
        aria-describedby={id + "-device"} onChange={event => onSelect(event.target.value)}>
        <option value="">Select a device</option>
        {devices.map(item => <option key={item.id} value={item.id}>{item.name} · {item.id}</option>)}
      </select>
      <button type="button" ref={refresh} onClick={() => onAction({ type: "refresh", owner })}>Refresh</button>
    </div>
    <div id={id + "-device"}>
      {!devices.length && !notice && <p>No USB measurement devices found.</p>}
      {selected && <code>{selected}</code>}
      {device?.unavailable && <p>{device.unavailable}</p>}
      {disabling && <p>Saving Disable Hardware will release any reservation.</p>}
    </div>
    <div className="hardware-actions">
      <button type="button" disabled={!canReserve} onClick={() => onAction({ type: "connect", owner, id: selected })}>
        Reserve for this schematic
      </button>
      <button type="button" disabled={!session} onClick={() => session && onAction({ type: "disconnect", owner, token: session.token })}>
        Release
      </button>
      <button type="button" disabled={!session} onClick={() => session && onAction({ type: "information", owner, token: session.token })}>
        HW Information
      </button>
    </div>
    {notice && <p role="status" className="hardware-notice">{notice}</p>}
    <p>Reservations apply in TIARA only. Reserve and Release take effect immediately, even if you cancel.
      Streaming through vendor drivers is not available yet.</p>
    <Services services={services} />
  </section>;
}
