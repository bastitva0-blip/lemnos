import type { PastSession, Status } from './types';

export const outcome: Record<Status, string> = {
  waiting: 'Waiting',
  running: 'Running',
  idle: 'Idle',
  done: 'Done',
  error: 'Error',
};

/** Case-insensitive match on name, project, model or outcome. */
export function matches(s: PastSession, query: string): boolean {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  return [s.title, s.projectName, s.modelFamily, outcome[s.status]].some((f) => f?.toLowerCase().includes(q));
}
