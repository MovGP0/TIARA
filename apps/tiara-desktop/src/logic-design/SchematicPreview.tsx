import { names } from "./types";

// Show the two logical levels, independent of the physical two-input gate layout.
export function SchematicPreview({ cover }: { cover: string[] })
{
  const products = cover.map(cube => [...cube].flatMap((bit, i) =>
    bit === "-" ? [] : [{ name: names[i], inverted: bit === "0" }]));
  const rows = products.length || 1;
  const pitch = Math.max(2, ...products.map(group => group.length)) * 24 + 24;
  const height = rows * pitch;
  const middle = height / 2;
  const gateHeight = height - pitch + 44;
  const constant = !products[0]?.length;
  return <svg className="logic-preview" role="img" aria-label="Sum of products gate preview"
    width="376" height={height} viewBox={`0 0 376 ${height}`} textAnchor="middle">
    {constant ? <text x="54" y={middle}>{cover.length ? "1" : "0"}</text> :
      products.map((group, i) =>
      {
        const half = group.length * 12;
        return <g key={cover[i]} transform={`translate(0 ${(i + 0.5) * pitch})`}>
          {group.map(({ name, inverted }, index) =>
          {
            const y = index * 24 - half + 12;
            const x = group.length === 1 && !inverted ? 248 : 102;
            return <g key={name}>
              <text x="30" y={y}>{name}</text>
              {group.length === 1 && inverted ? <>
                <path d="M44,0 H102 M162,0 H248" />
                <rect x="102" y="-18" width="50" height="36" />
                <text x="127" y="0">1</text>
                <circle cx="157" cy="0" r={5} />
              </> : <>
                <path d={`M44,${y} H${inverted ? x - 10 : x}`} />
                {inverted && <circle cx={x - 5} cy={y} r={5} />}
              </>}
            </g>;
          })}
          {group.length > 1 && <>
            <rect x="102" y={-half} width="50" height={2 * half} />
            <text x="127" y="0">&amp;</text>
            <path d="M152,0 H248" />
          </>}
        </g>;
      })}
    {rows > 1 && <>
      <rect x="248" y={middle - gateHeight / 2} width="50" height={gateHeight} />
      <text x="273" y={middle}>≥1</text>
    </>}
    <path d={`M${constant ? 68 : rows > 1 ? 298 : 248},${middle} H326`} />
    <text x="350" y={middle}>Fout</text>
  </svg>;
}
