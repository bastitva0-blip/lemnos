/** Words for how close spend is to the cap; text only, no colour. */
export function capState(spent: number, cap: number, warnPct: number): string | null {
  if (cap <= 0) return null;
  const pct = (spent / cap) * 100;
  if (pct >= 100) return 'Daily cap reached';
  if (pct >= warnPct) return 'Near your daily cap';
  return null;
}
