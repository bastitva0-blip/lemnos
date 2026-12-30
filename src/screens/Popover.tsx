import { getCurrentWindow } from '@tauri-apps/api/window';
import { isTauri } from '@tauri-apps/api/core';
import { useEffect, useRef } from 'react';
import { Button, Kbd, SessionRow } from '../components/ui';
import { usd } from '../lib/format';
import { fitPopover, openMain, openSession } from '../lib/ipc';
import { detectPlatform } from '../lib/platform';
import { toRows } from '../lib/rows';
import { useSnapshot } from '../lib/useSnapshot';
import { listState } from '../lib/listState';
import { ListPlaceholder } from './states';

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

  useEffect(() => {
    const mac = detectPlatform() === 'macos';
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && isTauri()) getCurrentWindow().hide();
      if (e.key === '0' && (mac ? e.metaKey : e.ctrlKey)) openMain();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  const state = listState(snap);
  const active = snap?.sessions.filter((s) => s.status !== 'done') ?? [];

  return (
    <div ref={root} className="flex flex-col bg-bg p-3 text-fg">
      <header className="flex items-baseline justify-between px-3 pb-3">
        <p className="font-mono text-mono tabular-nums">
          {snap ? usd(snap.totals.todayUsd) : '—'} <span className="text-fg2">today</span>
        </p>
        {snap && <p className="font-mono text-mono-sm tabular-nums text-fg2">{usd(snap.totals.weekUsd)} this week</p>}
      </header>
      <div className="border-t border-line" />

      {state !== 'list' ? (
        <ListPlaceholder state={state} />
      ) : active.length === 0 ? (
        <p className="px-3 py-6 text-center text-small text-fg2">No active sessions.</p>
      ) : (
        // Six rows, then scroll.
        <div className="max-h-[504px] divide-y divide-line overflow-y-auto pt-2">
          {toRows(active, now).map((r) => (
            // The divider sits on a plain wrapper; on the rounded row it would curve at the ends.
            <div key={r.id} className="py-px">
              <SessionRow s={r} onOpen={() => openSession(r.id)} />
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
