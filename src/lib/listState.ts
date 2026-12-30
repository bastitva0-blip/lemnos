import type { Snapshot } from './types';

export type ListState = 'loading' | 'no-logs' | 'empty' | 'list';

/** What to show instead of the session list. */
export function listState(snap: Snapshot | null): ListState {
  if (!snap) return 'loading';
  const { roots, missingRoots } = snap.debug;
  if (snap.sessions.length === 0 && roots.length > 0 && missingRoots.length === roots.length) return 'no-logs';
  return snap.sessions.length === 0 ? 'empty' : 'list';
}
