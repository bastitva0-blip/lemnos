export const usd = (n: number) => `$${n.toFixed(2)}`;

export const ctx = (pct: number) => `${Math.round(pct)}% ctx`;

export function ago(secs: number): string {
  if (secs < 60) return `${Math.max(0, Math.floor(secs))}s ago`;
  if (secs < 3600) return `${Math.floor(secs / 60)}m ago`;
  if (secs < 86400) return `${Math.floor(secs / 3600)}h ago`;
  return `${Math.floor(secs / 86400)}d ago`;
}

export function tokens(n: number): string {
  if (n < 1000) return String(n);
  if (n < 1_000_000) return `${(n / 1000).toFixed(1).replace(/\.0$/, '')}k`;
  return `${(n / 1_000_000).toFixed(1).replace(/\.0$/, '')}M`;
}
