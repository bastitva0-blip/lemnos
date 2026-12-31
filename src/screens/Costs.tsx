import { useState } from 'react';
import { SectionLabel } from '../components/ui';
import { usd } from '../lib/format';
import { isEstimate, usePrefs } from '../lib/prefs';
import type { Breakdown, Slice, Snapshot } from '../lib/types';

type Period = 'today' | 'week' | 'month';
const PERIODS: { id: Period; label: string }[] = [
  { id: 'today', label: 'Today' },
  { id: 'week', label: 'This week' },
  { id: 'month', label: 'This month' },
];

function Tile({ label, value }: { label: string; value: number }) {
  return (
    <div>
      <p className="font-mono text-title tabular-nums">{usd(value)}</p>
      <p className="text-label uppercase text-fg2">{label}</p>
    </div>
  );
}

/** One monochrome bar per item, scaled to the largest. */
export function Bars({ items, label }: { items: Slice[]; label: string }) {
  if (items.length === 0) return <p className="text-small text-fg2">No spend in this period.</p>;
  const max = Math.max(...items.map((i) => i.usd)) || 1;
  return (
    <ul aria-label={label} className="space-y-2">
      {items.map((i) => (
        <li key={i.name} className="grid grid-cols-[160px_1fr_72px] items-center gap-3 text-small">
          <span className="truncate" title={i.name}>
            {i.name}
          </span>
          <span className="h-2 rounded-sm bg-s3">
            <span className="block h-2 rounded-sm bg-fg" style={{ width: `${(i.usd / max) * 100}%` }} />
          </span>
          <span className="text-right font-mono text-mono tabular-nums">{usd(i.usd)}</span>
        </li>
      ))}
    </ul>
  );
}

/** One bar per day this month, scaled to the busiest day; today is drawn solid and labelled. */
export function Trend({ days }: { days: { date: string; usd: number }[] }) {
  if (days.length === 0) return null;
  const max = Math.max(...days.map((d) => d.usd)) || 1;
  const last = days.length - 1;
  return (
    <div>
      <ul aria-label="Spend per day this month" className="flex h-16 items-end gap-[3px]">
        {days.map((d, i) => (
          <li
            key={d.date}
            title={`${d.date}: ${usd(d.usd)}`}
            aria-label={`${d.date}${i === last ? ' (today)' : ''}: ${usd(d.usd)}`}
            className={`flex-1 rounded-t-sm ${i === last ? 'bg-fg' : 'bg-s3'}`}
            style={{ height: `${Math.max(2, (d.usd / max) * 100)}%` }}
          />
        ))}
      </ul>
      <div className="mt-1 flex justify-between font-mono text-mono-sm text-fg2">
        <span>{days[0].date.slice(5)}</span>
        <span className="text-fg">Today {usd(days[last].usd)}</span>
      </div>
    </div>
  );
}

export function Costs({ snap }: { snap: Snapshot | null }) {
  const [prefs] = usePrefs();
  const [period, setPeriod] = useState<Period>('month');
  if (!snap) return <p className="text-small text-fg2">Loading…</p>;
  const t = snap.totals;
  const split: Breakdown = snap.costs[period];
  return (
    <div className="space-y-8">
      <h1 className="text-title font-semibold">Costs</h1>
      <div className="grid grid-cols-3 gap-6">
        <Tile label="Today" value={t.todayUsd} />
        <Tile label="This week" value={t.weekUsd} />
        <Tile label="This month" value={t.monthUsd} />
      </div>
      <p className="max-w-prose text-small text-fg2">
        {isEstimate(prefs)
          ? 'API equivalent: what this usage would cost at API list prices, worked out from token counts. Your subscription price is not included.'
          : 'API equivalent, worked out from token counts at API list prices. Your invoice may differ slightly.'}
      </p>
      {t.incomplete && (
        <p className="max-w-prose text-small" role="note">
          Totals are incomplete: Lemnos has no price for{' '}
          {snap.costs.unpricedModels.length ? snap.costs.unpricedModels.join(', ') : 'some models'}, so their spend is
          left out.
        </p>
      )}

      <div role="tablist" aria-label="Period" className="flex gap-1">
        {PERIODS.map((p) => (
          <button
            key={p.id}
            role="tab"
            aria-selected={period === p.id}
            onClick={() => setPeriod(p.id)}
            className={`rounded-md px-3 py-1 text-small ${period === p.id ? 'bg-s2 font-medium text-fg' : 'text-fg2'}`}
          >
            {p.label}
          </button>
        ))}
      </div>
      {period === 'month' && (
        <section className="space-y-3">
          <SectionLabel>Per day</SectionLabel>
          <Trend days={snap.costs.daily} />
        </section>
      )}
      <section className="space-y-3">
        <SectionLabel>By project</SectionLabel>
        <Bars items={split.byProject} label="Spend by project" />
      </section>
      <section className="space-y-3">
        <SectionLabel>By model</SectionLabel>
        <Bars items={split.byModel} label="Spend by model" />
      </section>
    </div>
  );
}
