import { isTauri } from '@tauri-apps/api/core';
import { useCallback, useEffect, useState } from 'react';
import { NavItem } from '../components/ui';
import { onOpenSession } from '../lib/ipc';
import { detectPlatform } from '../lib/platform';
import { useSnapshot } from '../lib/useSnapshot';
import { SessionDetail } from './SessionDetail';
import { Sessions } from './Sessions';
import { TitleBar } from './TitleBar';

export default function MainWindow({ initialSession = null }: { initialSession?: string | null }) {
  const platform = detectPlatform();
  const { snap, now } = useSnapshot();
  const [open, setOpen] = useState<string | null>(initialSession);
  const back = useCallback(() => setOpen(null), []);

  useEffect(() => {
    if (!isTauri()) return;
    const unlisten = onOpenSession(setOpen);
    return () => {
      unlisten.then((u) => u());
    };
  }, []);

  return (
    <div className="relative flex h-full flex-col bg-bg text-fg">
      <TitleBar platform={platform} />
      <div className="flex min-h-0 flex-1">
        <nav
          aria-label="Main"
          className={`flex w-[200px] shrink-0 flex-col bg-s1 p-2 ${platform === 'macos' ? 'pt-[52px]' : 'pt-3'}`}
        >
          <p className="px-2 pb-4 text-heading font-medium tracking-[-0.02em]">lemnos</p>
          <NavItem selected count={snap?.totals.sessions} onClick={back}>
            Sessions
          </NavItem>
          <p className="mt-auto px-2 pb-1 text-small text-fg2">Codex and OpenCode — coming soon</p>
        </nav>
        <main className={`min-w-0 flex-1 overflow-y-auto p-6 ${platform === 'macos' ? 'pt-[52px]' : ''}`}>
          {open ? (
            <SessionDetail id={open} snap={snap} now={now} onBack={back} />
          ) : (
            <Sessions snap={snap} now={now} onOpen={setOpen} />
          )}
        </main>
      </div>
    </div>
  );
}
