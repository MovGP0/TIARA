import { engineeringReading } from "../analysis-results/axes";
import type { NetlistVoltage } from "./types";

export function DcVoltages({ rows, close }: { rows: NetlistVoltage[]; close: () => void })
{
  return <section className="netlist-dc" aria-label="DC nodal voltages">
    <header>
      <h3>DC nodal voltages</h3>
      <button type="button" aria-label="Close DC nodal voltages" onClick={close}>{"\u00d7"}</button>
    </header>
    <p>Reference node 0</p>
    <table aria-label="DC voltages relative to node 0">
      <thead><tr><th scope="col">Node</th><th scope="col">Voltage</th></tr></thead>
      <tbody>{rows.map(row => <tr key={row.node}>
        <th scope="row">{row.node}</th>
        <td title={row.volts + " V"}>{engineeringReading(row.volts, "V")}</td>
      </tr>)}</tbody>
    </table>
  </section>;
}
