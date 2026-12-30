/** Only the live sheet defines ink replacements. Keep standalone SVG fallbacks. */
export function symbolPaint(rgb: number[]): string
{
  const hex = rgb.map(channel => channel.toString(16).padStart(2, "0")).join("");
  const fallback = hex === "000000" ? "currentColor"
    : hex === "ffffff" ? "var(--symbol-paper, rgb(255 255 255))" : `rgb(${rgb.join(" ")})`;
  return `var(--ink-${hex}, ${fallback})`;
}
