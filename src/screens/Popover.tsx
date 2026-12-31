import { getCurrentWindow } from '@tauri-apps/api/window';
import { isTauri } from '@tauri-apps/api/core';
import { useEffect, useRef } from 'react';
import { Button, Kbd, SessionRow, SpendBar } from '../components/ui';
import { usd } from '../lib/format';
import { fitPopover, openMain, openSession } from '../lib/ipc';
import { detectPlatform } from '../lib/platform';
import { toRows } from '../lib/rows';
import { useSnapshot } from '../lib/useSnapshot';
import { listState } from '../lib/listState';
import { decide, keyboardTarget, markSeen } from '../lib/approve';
import { ListPlaceholder } from './states';
import { isEstimate, usePrefs } from '../lib/prefs';

export default function Popover() {
  const { snap, now } = useSnapshot();
  const root = useRef<HTMLDivElement>(null);

  // The window follows the content height, so it never shows empty space or a scrollbar it does not need.
  useEffect(() => {
    if (!isTauri() || !root.current) return;
    const el = root.current;
    const ro = new ResizeObserver(() => fitPopover(Math.ceil(el.getBoundingClientRect().height)));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const state = listState(snap);
  const [prefs] = usePrefs();
  const active = snap?.sessions.filter((s) => s.status !== 'done') ?? [];
  const rows = toRows(active, now);
  const target = keyboardTarget(rows);
  const shownIds = rows.map((r) => r.approvalId).join(',');
  useEffect(() => markSeen(shownIds.split(',').map(Number)), [shownIds]);

  useEffect(() => {
    const mac = detectPlatform() === 'macos';
    const onKey = (e: KeyboardEvent) => {
      const mod = mac ? e.metaKey : e.ctrlKey;
      if (e.key === 'Escape' && isTauri()) getCurrentWindow().hide();
      if (e.key === '0' && mod) openMain();
      if (e.key === 'Enter' && mod && target) decide(target, true, 'keyboard');
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [target]);

  return (
    <div ref={root} className="flex flex-col bg-bg p-3 text-fg">
      {snap && prefs?.dailyCapUsd != null ? (
        <header className="px-3 pb-3">
          <SpendBar
            spent={snap.totals.todayUsd}
            cap={prefs.dailyCapUsd}
            warnPct={prefs.warnPct}
            label={isEstimate(prefs) ? 'today (API eq.)' : 'today'}
            right={
              <p className="shrink-0 font-mono text-mono-sm tabular-nums text-fg2">
                {usd(snap.totals.weekUsd)} this week
              </p>
            }
          />
        </header>
      ) : (
        <header className="flex items-baseline justify-between gap-4 px-3 pb-3">
          <p className="font-mono text-mono tabular-nums">
            {snap ? usd(snap.totals.todayUsd) : '—'} <span className="text-fg2">today</span>
          </p>
          {snap && <p className="font-mono text-mono-sm tabular-nums text-fg2">{usd(snap.totals.weekUsd)} this week</p>}
        </header>
      )}

      <div className="border-t border-line" />

      {state !== 'list' ? (
        <ListPlaceholder state={state} />
      ) : active.length === 0 ? (
        <p className="px-3 py-6 text-center text-small text-fg2">No active sessions.</p>
      ) : (
        // Six rows, then scroll.
        <div className="max-h-[504px] divide-y divide-line overflow-y-auto pt-2">
          {rows.map((r) => (
            // The divider sits on a plain wrapper; on the rounded row it would curve at the ends.
            <div key={r.id} className="py-px">
              <SessionRow
                s={r}
                onOpen={() => openSession(r.id)}
                onApprove={() => decide(r, true, 'click')}
                onDeny={() => decide(r, false, 'click')}
                onInspect={() => openSession(r.id)}
              />
            </div>
          ))}
        </div>
      )}

      <footer className="mt-2 flex items-center justify-between border-t border-line px-3 pt-3">
        <span className="text-small text-fg2">
          {snap
            ? `${snap.totals.sessions} ${snap.totals.sessions === 1 ? 'session' : 'sessions'} this week · sorted by attention`
            : ''}
        </span>
        <Button variant="tertiary" size="popover" onClick={() => openMain()} hint={<Kbd action="openMain" />}>
          Open Lemnos
        </Button>
      </footer>
    </div>
  );
}
