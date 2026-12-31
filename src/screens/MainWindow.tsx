import { isTauri } from '@tauri-apps/api/core';
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { NavItem } from '../components/ui';
import { supportedAgents } from '../lib/agents';
import { firstRunNeeded, onNavigate, onOpenSession } from '../lib/ipc';
import { Costs } from './Costs';
import { History } from './History';
import { detectPlatform } from '../lib/platform';
import { usePastSessions, useSnapshot } from '../lib/useSnapshot';
import { SessionDetail } from './SessionDetail';
import { Sessions } from './Sessions';
import { Settings } from './Settings';
import { FirstRun } from './FirstRun';
import { HookBanner } from './HookBanner';
import { TitleBar } from './TitleBar';

export default function MainWindow({
  initialSession = null,
  initialScreen = null,
}: {
  initialSession?: string | null;
  initialScreen?: string | null;
}) {
  const platform = detectPlatform();
  const { snap, now } = useSnapshot();
  const [screen, setScreen] = useState<'sessions' | 'history' | 'costs' | 'settings'>(
    initialScreen === 'costs' || initialScreen === 'settings' || initialScreen === 'history'
      ? initialScreen
      : 'sessions',
  );
  const [open, setOpen] = useState<string | null>(initialScreen === 'history' ? null : initialSession);
  const [pastOpen, setPastOpen] = useState<string | null>(initialScreen === 'history' ? initialSession : null);
  const [welcome, setWelcome] = useState(false);
  const [fix, setFix] = useState<'install' | 'remove' | undefined>(undefined);

  useEffect(() => {
    if (isTauri()) firstRunNeeded().then(setWelcome, () => setWelcome(false));
  }, []);
  const scroller = useRef<HTMLElement>(null);
  const listScroll = useRef(0);

  // Remember where the list was, so going back lands on the same rows.
  const show = useCallback((id: string) => {
    setOpen((current) => {
      if (current === null && scroller.current) listScroll.current = scroller.current.scrollTop;
      return id;
    });
    setScreen('sessions');
  }, []);
  const back = useCallback(() => {
    setOpen(null);
    setScreen('sessions');
    setWelcome(false);
  }, []);
  const settings = (start?: 'install' | 'remove') => {
    setFix(start);
    setWelcome(false);
    setScreen('settings');
  };

  // A detail starts at the top; the list returns to its previous position.
  useLayoutEffect(() => {
    if (scroller.current) scroller.current.scrollTop = open ? 0 : listScroll.current;
  }, [open]);

  useEffect(() => {
    if (!isTauri()) return;
    const unlisten = onOpenSession(show);
    const unnav = onNavigate((s) => {
      if (s === 'settings') {
        setFix(undefined);
        setWelcome(false);
        setScreen('settings');
      }
    });
    return () => {
      unlisten.then((u) => u());
      unnav.then((u) => u());
    };
  }, [show]);

  return (
    <div className="relative flex h-full flex-col bg-bg text-fg">
      <TitleBar platform={platform} />
      <div className="flex min-h-0 flex-1">
        <nav
          aria-label="Main"
          className={`flex w-[200px] shrink-0 flex-col bg-s1 p-2 ${platform === 'macos' ? 'pt-[52px]' : 'pt-3'}`}
        >
          <p className="px-2 pb-4 text-heading font-medium tracking-[-0.02em]">lemnos</p>
          <NavItem selected={screen === 'sessions'} count={snap?.totals.sessions} onClick={back}>
            Sessions
          </NavItem>
          <NavItem
            selected={screen === 'history'}
            onClick={() => {
              setWelcome(false);
              setPastOpen(null);
              setScreen('history');
            }}
          >
            History
          </NavItem>
          <NavItem
            selected={screen === 'costs'}
            onClick={() => {
              setWelcome(false);
              setScreen('costs');
            }}
          >
            Costs
          </NavItem>
          <NavItem selected={screen === 'settings'} onClick={() => settings()}>
            Settings
          </NavItem>
          <p className="mt-auto px-2 pb-1 text-small text-fg2">
            {supportedAgents()} today · Codex, OpenCode and Antigravity coming
          </p>
        </nav>
        <main
          ref={scroller}
          className={`min-w-0 flex-1 overflow-y-auto p-6 ${platform === 'macos' ? 'pt-[52px]' : ''}`}
        >
          {welcome ? (
            <FirstRun snap={snap} onDone={back} />
          ) : screen === 'history' ? (
            pastOpen ? (
              <SessionDetail key={pastOpen} id={pastOpen} snap={snap} now={now} past onBack={() => setPastOpen(null)} />
            ) : (
              <PastList now={now} onOpen={setPastOpen} />
            )
          ) : screen === 'costs' ? (
            <Costs snap={snap} />
          ) : screen === 'settings' ? (
            <Settings key={fix ?? 'plain'} snap={snap} start={fix} onShowWelcome={() => setWelcome(true)} />
          ) : open ? (
            <SessionDetail key={open} id={open} snap={snap} now={now} onBack={back} />
          ) : (
            <>
              <HookBanner onFix={settings} />
              <Sessions snap={snap} now={now} onOpen={show} />
            </>
          )}
        </main>
      </div>
    </div>
  );
}

/** Mounted only while History shows, so the index is read fresh each visit. */
function PastList({ now, onOpen }: { now: number; onOpen: (id: string) => void }) {
  return <History list={usePastSessions(now)} now={now} onOpen={onOpen} />;
}
