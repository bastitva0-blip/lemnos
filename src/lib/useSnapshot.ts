import { isTauri } from '@tauri-apps/api/core';
import { useEffect, useState } from 'react';
import { fixtureDetail, fixturePastDetail, fixturePastSessions, fixtureSnapshot } from '../fixtures/snapshot';
import { useFixtures } from './devFlags';
import { getSessionDetail, getSnapshot, onSessionsUpdate, pastSessionDetail, pastSessions } from './ipc';
import type { PastSession, SessionDetail, Snapshot } from './types';

/** Latest snapshot (null until the first arrives) and when it arrived, for relative times. */
export interface Live {
  snap: Snapshot | null;
  now: number;
}

const stamp = (snap: Snapshot | null): Live => ({ snap, now: Date.now() });

export function useSnapshot(): Live {
  const [live, setLive] = useState<Live>(() => stamp(useFixtures ? fixtureSnapshot() : null));
  useEffect(() => {
    if (useFixtures) {
      const t = setInterval(() => setLive(stamp(fixtureSnapshot())), 1000);
      return () => clearInterval(t);
    }
    if (!isTauri()) return;
    let cancelled = false;
    getSnapshot().then((s) => !cancelled && setLive(stamp(s)));
    const unlisten = onSessionsUpdate((s) => !cancelled && setLive(stamp(s)));
    return () => {
      cancelled = true;
      unlisten.then((u) => u());
    };
  }, []);
  return live;
}

/** One session with its turns, refreshed with every snapshot. undefined while loading. */
/** `past` also reads a transcript the scan skipped (History); null then means the log is gone. */
export function useSessionDetail(
  id: string,
  snap: Snapshot | null,
  now: number,
  past = false,
): SessionDetail | null | undefined {
  const [fetched, setFetched] = useState<{ id: string; detail: SessionDetail | null } | null>(null);
  useEffect(() => {
    if (useFixtures || !isTauri()) return;
    let cancelled = false;
    (past ? pastSessionDetail : getSessionDetail)(id).then((detail) => !cancelled && setFetched({ id, detail }));
    return () => {
      cancelled = true;
    };
  }, [id, snap, past]);
  if (useFixtures) return (past ? fixturePastDetail : fixtureDetail)(id, now);
  return fetched?.id === id ? fetched.detail : undefined;
}

/** Lemnos's session index for the History screen; undefined while loading. */
export function usePastSessions(now: number): PastSession[] | undefined {
  const [list, setList] = useState<PastSession[] | undefined>(undefined);
  useEffect(() => {
    if (useFixtures || !isTauri()) return;
    let cancelled = false;
    pastSessions().then((l) => !cancelled && setList(l));
    return () => {
      cancelled = true;
    };
  }, []);
  return useFixtures ? fixturePastSessions(now) : list;
}
