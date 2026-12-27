import { useLayoutEffect, useRef, useState } from "react";
import type { HardwareAction, HardwareInfo } from "./types";

export function useTestcard(owner: string | undefined, available: boolean,
  send: (action: HardwareAction) => Promise<HardwareInfo>, report: (message: string) => void)
{
  const [hardware, setHardware] = useState<HardwareInfo | null>(null);
  const [disabled, setDisabled] = useState(false);
  const latest = useRef<HardwareInfo | null>(null);
  const pending = useRef(false);

  useLayoutEffect(() =>
  {
    setHardware(null);
    return () => { latest.current = null; };
  }, [owner]);

  function onHardwareInfo(info: HardwareInfo | null | undefined, disabled: boolean)
  {
    if (info && info.owner !== owner) { return; }
    setDisabled(disabled);
    // Reading or saving preferences alone does not release a reservation.
    if (!disabled && info === undefined) { return; }
    latest.current = disabled ? null : info ?? null;
    setHardware(latest.current);
  }

  const info = hardware?.owner === owner ? hardware : null;
  const session = info?.session;
  const active = session && info.testcard?.active;
  const unavailable = disabled ? "Hardware is disabled. Enable it in T&M Options first." :
    !session ? "Reserve a USB device in T&M Options → HW Setup first." :
      !info.testcard ? "The reserved device has no testcard provider." : undefined;
  const openReason = unavailable ?? (active ? "A testcard is already open for this schematic." : undefined);
  const closeReason = unavailable ?? (active ? undefined : "No testcard is open for this schematic.");

  async function change(action: "open" | "close")
  {
    if (!available || unavailable || !owner || !session || latest.current !== info || pending.current) { return; }
    if (action !== (active ? "close" : "open")) { return; }
    pending.current = true;
    report("");
    try
    {
      const result = await send(active ?
        { type: "closeTestcard", owner, token: session.token, cardToken: active.token } :
        { type: "openTestcard", owner, token: session.token });
      if (latest.current !== info) { return; }
      if (result.owner !== owner || (result.session &&
          (result.session.id !== session.id || result.session.token !== session.token)))
      { throw new Error("The hardware reservation changed. Refresh HW Setup."); }
      if (active && result.session && result.testcard?.active !== null)
      {
        if (result.testcard?.active?.token !== active.token)
        { throw new Error("The active testcard changed. Refresh HW Setup."); }
        throw new Error(result.notice ?? "The testcard did not close. Refresh HW Setup.");
      }
      onHardwareInfo(result, false);
      if (!result.session) { report(result.notice ?? "The device reservation ended. Refresh HW Setup."); }
      else if (!active && !result.testcard?.active)
      { report(result.notice ?? "No testcard opened. Refresh HW Setup."); }
    }
    catch (error)
    {
      if (latest.current === info) { report(error instanceof Error ? error.message : String(error)); }
    }
    finally { pending.current = false; }
  }

  return {
    onHardwareInfo, active,
    open: { disabled: !available || !!openReason, reason: openReason, run: () => { void change("open"); } },
    close: { disabled: !available || !!closeReason, reason: closeReason, run: () => { void change("close"); } },
  };
}
