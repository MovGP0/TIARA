import { importFilterDtb } from "../bridge";
import { Magnitude } from "./Response";
import { fromDtb, type DtbFilter } from "./settings";

export async function readDtb(file: File)
{
  if (file.size > 64 * 1024) { throw Error("DTB file exceeds 64 KiB."); }
  const original = Array.from(new Uint8Array(await file.arrayBuffer()));
  return fromDtb(await importFilterDtb(original), original);
}

export function StoredDtb({ filter }: { filter: DtbFilter })
{
  const { description, order, gain, sections, encoding, points } = filter;
  const edges = points.filter(({ hz }) => filter.edges.includes(hz));
  return <section className="filter-results filter-dtb" aria-label="Imported DTB">
    <h3>{description || "Imported filter"}</h3>
    <div className="filter-summary">
      <strong>Original DTB</strong><span>Order {order}</span><span>Gain {gain}</span><span>{encoding}</span>
    </div>
    <Magnitude spec={filter} preview={{ points, edges }} />
    <div className="filter-parts">
      <table aria-label="Original DTB coefficients">
        <thead><tr><th>Section</th>{["b₂", "b₁", "b₀", "a₂", "a₁", "a₀"].map(label =>
          <th key={label}>{label}</th>)}</tr></thead>
        <tbody>{sections.map((row, i) => <tr key={i}>
          <td>{i + 1}</td>
          {row.map((value, j) => <td key={j} title={String(value)}>{Number(value.toPrecision(6))}</td>)}
        </tr>)}</tbody>
      </table>
    </div>
    <p>The curve shows the original coefficients. Dashed lines mark the stricter limits in the file.
      Hover over a coefficient for its full precision.</p>
    <p>Check and Build use the current limits to synthesize a fresh circuit. Save DTB preserves the original
      coefficients when the filter is unchanged.</p>
  </section>;
}
