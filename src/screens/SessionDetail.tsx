import type React from 'react';
import { useEffect } from 'react';
import { Button, SectionLabel, StatusGlyph } from '../components/ui';
import { ago, ctx, tokens, usd } from '../lib/format';
import { secondsSince } from '../lib/rows';
import type { Snapshot, Turn } from '../lib/types';
import { useSessionDetail } from '../lib/useSnapshot';

const clock = (iso: string | null) =>
  iso ? new Date(iso).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' }) : '—';

function duration(t: Turn): string {
  if (!t.startedAt || !t.endedAt) return '—';
  const s = Math.max(0, Math.round((Date.parse(t.endedAt) - Date.parse(t.startedAt)) / 1000));
  return s < 60 ? `${s}s` : `${Math.floor(s / 60)}m ${s % 60}s`;
}

function Stat({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div>
      <dt className="text-label uppercase text-fg2">{label}</dt>
      <dd className="mt-1 font-mono text-mono tabular-nums">{children}</dd>
    </div>
  );
}

export function SessionDetail({
  id,
  snap,
  now,
  onBack,
}: {
  id: string;
  snap: Snapshot | null;
  now: number;
  onBack: () => void;
}) {
  const detail = useSessionDetail(id, snap, now);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && onBack();
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onBack]);

  const back = (
    <Button variant="tertiary" onClick={onBack} className="-ml-4">
      Back to sessions
    </Button>
  );
  if (detail === undefined) return back;
  if (detail === null) {
    return (
      <div>
        {back}
        <p className="mt-6 text-small text-fg2">This session is no longer in the logs.</p>
      </div>
    );
  }

  const { session: s, turns, subagents } = detail;
  const u = s.usage;
  const hasUsage = u.input + u.output + u.cacheRead + u.cacheWrite5m + u.cacheWrite1h > 0;
  return (
    <div className="space-y-8">
      <div>
        {back}
        <div className="mt-2 flex items-center gap-2">
          <StatusGlyph state={s.status} />
          <h1 className="text-title font-semibold">{s.projectName ?? s.id.slice(0, 8)}</h1>
          {s.modelFamily && <span className="font-mono text-mono-sm text-fg2">{s.modelFamily}</span>}
        </div>
        {s.projectPath && <p className="mt-1 pl-6 font-mono text-mono-sm text-fg2">{s.projectPath}</p>}
      </div>

      <dl className="grid grid-cols-4 gap-6 border-y border-line py-4">
        <Stat label="Cost (API equivalent)">{s.costUsd === null ? '—' : usd(s.costUsd)}</Stat>
        <Stat label="Context">{s.contextPct === null ? '—' : ctx(s.contextPct)}</Stat>
        <Stat label="Last activity">{ago(secondsSince(s.lastActivityAt, now))}</Stat>
        <Stat label="Started">{clock(s.startedAt)}</Stat>
        {hasUsage && (
          <>
            <Stat label="Input">{tokens(u.input)}</Stat>
            <Stat label="Output">{tokens(u.output)}</Stat>
            <Stat label="Cache read">{tokens(u.cacheRead)}</Stat>
            <Stat label="Cache write">{tokens(u.cacheWrite5m + u.cacheWrite1h)}</Stat>
          </>
        )}
      </dl>
      {s.reportedCostUsd !== null && (
        <p className="-mt-6 text-small text-fg2">
          Claude Code reports {usd(s.reportedCostUsd)}. Lemnos computes cost from token counts; the two can differ for
          resumed sessions.
        </p>
      )}

      {s.error && (
        <section>
          <SectionLabel>Last error</SectionLabel>
          <p className="rounded-md border border-line px-3 py-2 font-mono text-mono-sm">{s.error}</p>
        </section>
      )}

      {subagents.length > 0 && (
        <section>
          <SectionLabel>Subagents</SectionLabel>
          <ul className="divide-y divide-line">
            {subagents.map((a) => (
              <li key={a.id} className="flex justify-between py-2 pl-6">
                <span className="font-mono text-mono-sm text-fg2">{a.id.slice(0, 12)}</span>
                <span className="font-mono text-mono tabular-nums">{usd(a.costUsd)}</span>
              </li>
            ))}
          </ul>
        </section>
      )}

      <section>
        <SectionLabel>Turns</SectionLabel>
        {turns.length === 0 ? (
          <p className="text-small text-fg2">No turns recorded yet.</p>
        ) : (
          <ol className="divide-y divide-line">
            {[...turns].reverse().map((t) => (
              <li key={t.index} className="py-3">
                <div className="flex items-baseline gap-3">
                  <span className="text-heading font-semibold">Turn {t.index}</span>
                  <span className="font-mono text-mono-sm tabular-nums text-fg2">
                    {clock(t.startedAt)} · {duration(t)} · {tokens(t.outputTokens)} out
                  </span>
                  <span className="ml-auto font-mono text-mono tabular-nums">{usd(t.costUsd)}</span>
                </div>
                {t.error && <p className="mt-1 text-small underline">Error · {t.error}</p>}
                {t.actions.length > 0 && (
                  <ul className="mt-1 space-y-0.5">
                    {t.actions.map((a, i) => (
                      <li key={i} className="truncate text-small text-fg2">
                        {a}
                      </li>
                    ))}
                  </ul>
                )}
              </li>
            ))}
          </ol>
        )}
      </section>
    </div>
  );
}
