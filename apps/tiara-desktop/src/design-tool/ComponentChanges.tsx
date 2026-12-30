import type { DesignPreview } from "./types";
import "./design-tool.css";

export function ComponentChanges({ changes }: { changes: DesignPreview["changes"] })
{
  return <div className="design-table component-changes">
    <table aria-label="Proposed changes">
      <thead><tr><th>Component</th><th>Current</th><th>Proposed</th></tr></thead>
      <tbody>{changes.map(({ label, previous, value, displayPrevious, displayValue }) =>
        <tr key={label}>
          <td>{label}</td>
          <td title={previous}>{displayPrevious ?? previous}</td>
          <td title={value}>{displayValue ?? value}</td>
        </tr>)}</tbody>
    </table>
  </div>;
}
