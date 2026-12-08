/** The figure to show at progress t (0 to 1) of a count from `from` to `to`, eased out and whole. */
export function countAt(from: number, to: number, t: number): number {
  const p = Math.min(1, Math.max(0, t));
  const eased = 1 - (1 - p) ** 3;
  return Math.round(from + (to - from) * eased);
}
