import { engineeringReading } from "../analysis-results/axes";
import type { AcFrequency, NetlistVoltage } from "./types";

export function NodalVoltages({ rows, ac, close }: { rows: NetlistVoltage[]; ac: AcFrequency | null; close: () => void })
{
  const mode = ac ? "AC" : "DC";
  const title = mode + " nodal voltages";
  return <section className="netlist-voltages" aria-label={title}>
    <header>
      <h3>{title}</h3>
      <button type="button" aria-label={"Close " + title} onClick={close}>{"\u00d7"}</button>
    </header>
    <p>{ac && <><strong title={ac.hertz + " Hz"}>{engineeringReading(ac.hertz, "Hz")}</strong> · </>}Reference node 0</p>
    <table aria-label={mode + " voltages relative to node 0"}>
      <thead><tr><th scope="col">Node</th><th scope="col">{ac ? "Magnitude" : "Voltage"}</th>{ac && <th scope="col">Phase</th>}</tr></thead>
      <tbody>{rows.map(row => <tr key={row.node}>
        <th scope="row">{row.node}</th>
        <td title={row.volts + " V"}>{engineeringReading(row.volts, "V")}</td>
        {ac && <td title={row.volts === 0 ? "Phase is undefined at zero magnitude" : row.phaseDegrees + "°"}>
          {row.volts === 0 ? "—" : Number(row.phaseDegrees?.toPrecision(6)) + "°"}
        </td>}
      </tr>)}</tbody>
    </table>
  </section>;
}
