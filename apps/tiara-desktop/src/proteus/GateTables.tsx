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

const HEADERS = ["Gate", "D0", "D1", "Q", "Saved probe", "00", "01", "10", "11"];
const VECTORS = ["00", "01", "10", "11"];

function bit(value: boolean): string
{
  return value ? "1" : "0";
}

export function GateTables({ gates, devices, trace }: Props): ReactElement
{
  return (
    <details open className="proteus-table">
      <summary>Gate truth tables ({gates.length})</summary>
      <table aria-label="Gate truth tables">
        <caption>Each button shows the net number and its logic level. Select a net to trace its connections.</caption>
        <thead>
          <tr>{HEADERS.map((label) => <th key={label} scope="col">{label}</th>)}</tr>
        </thead>
        <tbody>
          {gates.map((gate) =>
          {
            const reference = devices[gate.device].reference || `Device ${gate.device + 1}`;
            const vector = (gate.inputs[0] ? 2 : 0) + (gate.inputs[1] ? 1 : 0);
            const q = gate.table[vector];
            const pins = [
              { pin: "D0", net: gate.nets[0], value: gate.inputs[0] },
              { pin: "D1", net: gate.nets[1], value: gate.inputs[1] },
              { pin: "Q", net: gate.nets[2], value: q },
            ];
            return (
              <tr key={gate.device}>
                <th scope="row">{reference} · {devices[gate.device].device}</th>
                {pins.map(({ pin, net, value }) => (
                  <td key={pin}>
                    <button type="button" aria-label={`Trace ${reference} ${pin} net ${net + 1}`} onClick={() => trace(net)}>
                      #{net + 1} · {bit(value)}
                    </button>
                  </td>
                ))}
                <td>
                  <em>{bit(gate.probe)}</em>
                  {gate.probe !== q && <span className="proteus-gap">Saved probe differs from Q {bit(q)}</span>}
                </td>
                {gate.table.map((value, index) => index === vector
                  ? <td key={VECTORS[index]} aria-current="true"><strong>{bit(value)}</strong></td>
                  : <td key={VECTORS[index]}>{bit(value)}</td>)}
              </tr>
            );
          })}
        </tbody>
      </table>
    </details>
  );
}
