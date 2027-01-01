import { Rsx } from "../instruments/Rsx";
import type { ReactElement } from "react";

export interface GatePreview
{
  device: number;
  nets: [number, number, number];
  inputs: [boolean, boolean];
  probe: boolean;
  table: [boolean, boolean, boolean, boolean];
}

interface Props
{
  gates: GatePreview[];
  devices: { reference: string; device: string }[];
  trace: (net: number) => void;
}

export function GateTables({ gates, devices, trace }: Props): ReactElement
{
  return <Rsx<{ net: number }> view="ProteusGateTables" snapshot={{ gates, devices }} send={({ net }) => trace(net)} />;
}
