import { Rsx } from "./Rsx";
import { createContext, useContext, useEffect, useMemo, useSyncExternalStore, type ReactNode } from "react";
import type { Part, Snapshot } from "../types";
import { DeviceBank, type DeviceRuntime } from "./deviceRuntime";
import type { Device } from "./preferenceTypes";
import "./recording.css";

const Bank = createContext<DeviceBank | null>(null);
const Unit = createContext<{ runtime: DeviceRuntime; part: Part; connected: boolean[] } | null>(null);

export function DeviceProvider({ sheet, children }: { sheet: Snapshot; children: ReactNode })
{
  // Switching tabs ends native acquisition but keeps each open sheet's samples.
  const banks = useMemo(() => new Map<string, { documentId: string; bank: DeviceBank }>(), []);
  const owner = sheet.interactiveOwner;
  const bank = useMemo(() => (owner && banks.get(owner)?.bank) || new DeviceBank(), [banks, owner]);
  const circuit = useMemo(() => JSON.stringify([sheet.parts, sheet.wires, sheet.netNames, sheet.virtualLabels]), [sheet]);
  useEffect(() =>
  {
    if (owner && sheet.documentId) { banks.set(owner, { documentId: sheet.documentId, bank }); }
    for (const [key, entry] of banks)
    {
      if (key !== owner && !sheet.documents?.some(tab => tab.id === entry.documentId)) { banks.delete(key); }
    }
  }, [banks, bank, sheet.documents, sheet.documentId, owner]);
  useEffect(() => () => bank.dispose(), [bank]);
  useEffect(() => bank.reconcile(sheet.parts), [bank, circuit]);
  return <Bank.Provider value={bank}>{children}</Bank.Provider>;
}

export function useDeviceBank() { return useContext(Bank); }
export function useUnit() { return useContext(Unit); }

export function UnitProvider({ sheet, part, device, slot, children }: {
  sheet: Snapshot; part: Part; device: Device; slot?: number; children: ReactNode;
})
{
  const bank = useDeviceBank();
  const runtime = bank?.get(part.id, part.kind, device, slot);
  useEffect(() => runtime?.show(), [runtime]);
  if (!runtime) { return <>{children}</>; }
  return <Unit.Provider value={{ runtime, part, connected: sheet.instrumentTerminals?.[part.id] ?? [] }}>
    {children}
  </Unit.Provider>;
}

export type LogCommand = "Toggle" | "Download" | "Clear";

export function logSnapshot(runtime: DeviceRuntime, name: string) {
  const { recording, log: { length, wrapped } } = runtime;
  return { name, recording, length, wrapped, live: runtime.view.state === "live" };
}

export function dispatchLog(runtime: DeviceRuntime, name: string, command: LogCommand) {
  switch (command) {
    case "Toggle": return runtime.toggle();
    case "Download": return runtime.download(name);
    case "Clear": return runtime.clear();
  }
}

function LogControls({ bank, runtime, name }: { bank: DeviceBank; runtime: DeviceRuntime; name: string }) {
  useSyncExternalStore(bank.subscribe, bank.snapshot);
  return <Rsx view="InstrumentLog" snapshot={logSnapshot(runtime, name)}
    send={(command: LogCommand) => dispatchLog(runtime, name, command)} />;
}

export function DeviceLog()
{
  const unit = useUnit();
  const bank = useDeviceBank();
  return unit && bank ? <LogControls bank={bank} runtime={unit.runtime} name={unit.part.label} /> : null;
}
