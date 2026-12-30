import { usd } from '../../lib/format';

export function SpendBar({ spent, cap, label = 'today' }: { spent: number; cap: number; label?: string }) {
  const pct = cap > 0 ? Math.min(100, (spent / cap) * 100) : 0;
  return (
    <div>
      <p className="font-mono text-mono tabular-nums">
        {usd(spent)}{' '}
        <span className="text-fg2">
          / {usd(cap)} {label}
        </span>
      </p>
      <div
        className="mt-2 h-px w-full bg-line"
        role="meter"
        aria-label={`Spend ${label}`}
        aria-valuemin={0}
        aria-valuemax={cap}
        aria-valuenow={spent}
      >
        <div className="h-px bg-fg" style={{ width: `${pct}%` }} />
      </div>
    </div>
  );
}
