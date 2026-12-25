export function VoltageInput({ ideal, megohms, disabled, change }: {
  ideal: boolean; megohms: number; disabled?: boolean; change: (ideal: boolean) => void;
})
{
  return <label>Input model
    <select value={ideal ? "ideal" : "realistic"} disabled={disabled}
      onChange={event => change(event.target.value === "ideal")}>
      <option value="realistic">Realistic · {megohms} MΩ</option>
      <option value="ideal">Ideal · ∞ Ω</option>
    </select>
  </label>;
}
