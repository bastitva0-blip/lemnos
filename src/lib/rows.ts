import type { SessionRowData } from '../components/ui';
import type { Session } from './types';

export const secondsSince = (iso: string | null, now = Date.now()) =>
  iso ? Math.max(0, (now - Date.parse(iso)) / 1000) : 0;

export function toRow(s: Session, now = Date.now()): SessionRowData {
  return {
    id: s.id,
    name: s.projectName ?? s.id.slice(0, 8),
    model: s.modelFamily,
    status: s.status,
    lastAction: s.status === 'error' ? (s.error ?? s.lastAction) : s.lastAction,
    costUsd: s.costUsd,
    contextPct: s.contextPct,
    secondsAgo: secondsSince(s.lastActivityAt, now),
    activity: s.activity,
  };
}
