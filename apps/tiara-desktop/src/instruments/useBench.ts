import { useMemo, useRef, useState } from "react";
import type { Snapshot } from "../types";
import { useControlledInstrument } from "./InstrumentProvider";
import type { BenchKey, BenchDevice, Panels } from "./benchTypes";
import type { Channel, Mode } from "./types";
import type { useInstrumentPreferences } from "./useInstrumentPreferences";
import type { Controls } from "./preferenceTypes";

export type Preferences<D extends BenchDevice> =
  Extract<ReturnType<typeof useInstrumentPreferences<D>>, { settings: Controls[D] }>;

export function useBench<D extends BenchDevice>(device: D, sheet: Snapshot, prefs: Preferences<D>, mode: Mode, channels: Channel[])
{
  const [initial] = useState(prefs.settings);
  const [retry, refresh] = useState(0);
  const [draft, setDraft] = useState<Controls[D]>();
  const [error, report] = useState("");
  const pending = useRef(0);
  const circuit = useMemo(() => JSON.stringify([retry, sheet.parts, sheet.wires, sheet.netNames, sheet.virtualLabels, sheet.notes]), [sheet, retry]);
  const { view, bench } = useControlledInstrument({
    channels, mode, bench: { initial, circuit, device }, frames: 1, stepPs: 1,
  });
  const panel = view.state === "live" ? view.device[device] as Panels[D] | undefined : undefined;
  const settings = draft ?? (panel?.settings as Controls[D] | undefined) ?? prefs.settings;
  async function send(command: BenchKey | { settings: Controls[D] })
  {
    const editing = typeof command === "object" && "settings" in command;
    if (editing) { pending.current++; setDraft(command.settings); }
    try
    {
      const result = await bench(command);
      report("");
      if (editing || (typeof command === "object" && "scan" in command && command.scan === "single")) { prefs.save(() => result.settings as Controls[D]); }
    }
    catch (why) { report(why instanceof Error ? why.message : String(why)); }
    finally { if (editing && --pending.current === 0) { setDraft(undefined); } }
  }
  return {
    panel, view, settings, send, error: view.state === "error" ? view.message : error,
    retry: () => { report(""); refresh(retry + 1); },
    change: (patch: Partial<Controls[D]>) => send({ settings: { ...settings, ...patch } }),
  };
}
