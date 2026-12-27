import { useEffect, useRef, useState } from "react";
import type { LcrControl, LcrPanel } from "./lcrTypes";
import { PanelKey } from "./controls/PanelControls";

export function LcrLimits({ panel, apply, cancel }: {
  panel: LcrPanel; apply: (command: LcrControl) => void; cancel: () => void;
})
{
  const current = panel.comparison?.type === "limits" ? panel.comparison.value : panel.profile.preferredLimit;
  const [slot, choose] = useState((current?.type === "user" ? 16 : 0) + (current?.value ?? 1));
  const [draft, edit] = useState<{ low: string; high: string } | null>(null);
  const number = slot > 16 ? slot - 16 : slot;
  const stored = (slot > 16 ? panel.profile.limits : panel.factory)[number - 1];
  const low = draft?.low ?? String(stored.low);
  const high = draft?.high ?? String(stored.high);
  const valid = [low, high].every(text => /^\d+$/.test(text)) && +low <= +high && +high <= 19999;
  // Measurements continue every 100 ms. Only a change to the selection
  // or counts should restart the three-second confirmation interval.
  const confirm = useRef(() => {});
  confirm.current = () =>
  {
    if (valid) { apply(slot > 16 ? { type: "user", number, limits: { low: +low, high: +high } } : { type: "factory", number }); }
  };
  useEffect(() =>
  {
    if (!valid) { return; }
    const timer = setTimeout(() => confirm.current(), 3000);
    return () => clearTimeout(timer);
  }, [slot, low, high, valid]);
  return <div className="lcr-options">
    <label>Limit set<select value={slot} onChange={event => { choose(+event.target.value); edit(null); }}>
      {["Factory", "User"].map((bank, index) => <optgroup key={bank} label={bank}>
        {panel.factory.map((_, i) => <option key={i} value={index * 16 + i + 1}>{bank} {i + 1}</option>)}
      </optgroup>)}
    </select></label>
    <div className="lcr-row">
      <label>Low<input inputMode="numeric" readOnly={slot <= 16} value={low}
        onChange={event => edit({ low: event.target.value, high })} /></label>
      <label>High<input inputMode="numeric" readOnly={slot <= 16} value={high}
        onChange={event => edit({ low, high: event.target.value })} /></label>
    </div>
    {valid ? <small>Hold confirms now. Sorting starts after 3 seconds of inactivity.</small> :
      <small role="alert">Use ordered counts from 0 to 19999.</small>}
    <div className="lcr-row">
      <PanelKey disabled={!valid} onPress={() => confirm.current()}>Hold</PanelKey>
      <PanelKey onPress={cancel}>Cancel</PanelKey>
    </div>
  </div>;
}
