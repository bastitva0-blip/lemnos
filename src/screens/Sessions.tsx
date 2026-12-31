import { Button, SessionRow } from '../components/ui';
import { decide } from '../lib/approve';
import { usd } from '../lib/format';
import { rescan } from '../lib/ipc';
import { logPaths } from '../lib/agents';
import { detectPlatform } from '../lib/platform';
import { toRows } from '../lib/rows';
import type { Snapshot, Totals } from '../lib/types';
import { listState } from '../lib/listState';
import { ListPlaceholder, LogWarnings } from './states';

function summary(t: Totals): string {
  const parts = [`${t.sessions} ${t.sessions === 1 ? 'session' : 'sessions'}`];
  if (t.waiting) parts.push(`${t.waiting} waiting`);
  if (t.errors) parts.push(`${t.errors} ${t.errors === 1 ? 'error' : 'errors'}`);
  if (t.running) parts.push(`${t.running} running`);
  return `${parts.join(' · ')} · Sorted by attention`;
}

function Spend({ label, value }: { label: string; value: number }) {
  return (
    <div className="text-right">
      <p className="font-mono text-mono tabular-nums">{usd(value)}</p>
      <p className="text-label uppercase text-fg2">{label}</p>
    </div>
  );
}

export function Sessions({ snap, now, onOpen }: { snap: Snapshot | null; now: number; onOpen: (id: string) => void }) {
  const state = listState(snap);
  return (
    <div className="flex min-h-full flex-col">
      <header className="flex items-end justify-between gap-6 pb-4">
        <div>
          <h1 className="text-title font-semibold">Sessions</h1>
          <p className="mt-1 text-small text-fg2">{snap ? summary(snap.totals) : ' '}</p>
        </div>
        {snap && (
          <div className="flex gap-6" aria-label="Spend, API equivalent">
            <Spend label="Today" value={snap.totals.todayUsd} />
            <Spend label="This week" value={snap.totals.weekUsd} />
            <Spend label="This month" value={snap.totals.monthUsd} />
          </div>
        )}
      </header>
      {snap?.totals.incomplete && (
        <p className="pb-3 text-small text-fg2">
          Some sessions use a model without a known price; totals leave them out.
        </p>
      )}
      {snap && <LogWarnings snap={snap} />}

      <div className="flex-1">
        {state !== 'list' ? (
          <ListPlaceholder state={state} />
        ) : (
          <div className="divide-y divide-line">
            {toRows(snap!.sessions, now).map((r) => (
              <div key={r.id} className="py-px">
                <SessionRow
                  s={r}
                  size="window"
                  onOpen={() => onOpen(r.id)}
                  onApprove={() => decide(r, true, 'click')}
                  onDeny={() => decide(r, false, 'click')}
                  onInspect={() => onOpen(r.id)}
                />
              </div>
            ))}
          </div>
        )}
      </div>

      <footer className="mt-6 flex items-center justify-between border-t border-line pt-3 text-small text-fg2">
        <span>
          Watching <span className="font-mono text-mono-sm">{logPaths(detectPlatform()).join(', ')}</span>
        </span>
        <Button variant="tertiary" onClick={() => rescan()}>
          Rescan
        </Button>
      </footer>
    </div>
  );
}
