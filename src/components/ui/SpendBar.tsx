import type { ReactNode } from 'react';
import { usd } from '../../lib/format';
import { capState } from '../../lib/spend';

/** Spend against a cap: the amount line (with optional text on the right), then a full-width bar. */
export function SpendBar({
  spent,
  cap,
  label = 'today',
  warnPct = 80,
  right,
}: {
  spent: number;
  cap: number;
  label?: string;
  warnPct?: number;
  right?: ReactNode;
}) {
  const pct = cap > 0 ? Math.min(100, (spent / cap) * 100) : 0;
  const state = capState(spent, cap, warnPct);
  return (
    <div>
      <div className="flex items-baseline justify-between gap-3">
        <p className="min-w-0 truncate font-mono text-mono tabular-nums">
          {usd(spent)}{' '}
          <span className="text-fg2">
            / {usd(cap)} {label}
          </span>
          {state && <span className="ml-2 font-sans text-small font-medium">{state}</span>}
        </p>
        {right}
      </div>
      <div
        className="mt-2 h-px w-full bg-line"
        role="meter"
        aria-label={`Spend ${label}`}
        aria-valuemin={0}
        aria-valuemax={cap}
        aria-valuenow={spent}
        aria-valuetext={state ?? undefined}
      >
        <div className="h-px bg-fg" style={{ width: `${pct}%` }} />
      </div>
    </div>
  );
}
