import { Rsx } from "../instruments/Rsx";
import type { AcFrequency, NetlistVoltage } from "./types";

export function NodalVoltages({ rows, ac, close }: { rows: NetlistVoltage[]; ac: AcFrequency | null; close: () => void })
{
  return <Rsx view="NodalVoltages" snapshot={{ rows, ac }} send={close} />;
}
