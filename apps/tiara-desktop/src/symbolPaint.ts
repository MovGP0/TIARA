/** Native neutral ink and paper follow the UI surface. Explicit colours stay
 * unchanged; the Rust geometry and source paint remain intact. */
export function symbolPaint(rgb: number[]): string
{
  if (rgb.every((channel) => channel === 0)) { return "currentColor"; }
  if (rgb.every((channel) => channel === 255)) { return "var(--symbol-paper, rgb(255 255 255))"; }
  return `rgb(${rgb.join(" ")})`;
}
