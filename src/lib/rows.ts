import type { SessionRowData } from '../components/ui';
import { ago } from './format';
import type { Session } from './types';

export const secondsSince = (iso: string | null, now = Date.now()) =>
  iso ? Math.max(0, (now - Date.parse(iso)) / 1000) : 0;

const segments = (p: string) => p.split(/[\\/]+/).filter(Boolean);

/** The line under the name: what it is doing, its error, or how it ended. */
function statusLine(s: Session, now: number): string | null {
  const turns = `${s.turnCount} ${s.turnCount === 1 ? 'turn' : 'turns'}`;
  if (s.status === 'done') {
    return s.lastTurnError
      ? `Ended with an error · ${turns}`
      : `Finished ${ago(secondsSince(s.lastActivityAt, now))} · ${turns}`;
  }
  if (s.status === 'error') return s.error ?? s.lastAction;
  if (s.possiblyWaiting && s.status !== 'waiting') {
    return s.lastAction
      ? `Possibly waiting for approval in the terminal · ${s.lastAction}`
      : 'Possibly waiting for approval in the terminal';
  }
  return s.lastAction;
}

/**
 * Rows for the sessions shown together. The name is the session title; the project folder is
 * secondary, with its parent folder added when two visible sessions share a folder name.
 */
export function toRows(sessions: Session[], now: number): SessionRowData[] {
  const count = new Map<string, number>();
  for (const s of sessions) if (s.projectName) count.set(s.projectName, (count.get(s.projectName) ?? 0) + 1);
  return sessions.map((s) => {
    const parts = s.projectPath ? segments(s.projectPath) : [];
    const parent = parts.length > 1 ? parts[parts.length - 2] : null;
    const folder =
      s.projectName && (count.get(s.projectName) ?? 0) > 1 && parent ? `${s.projectName} · ${parent}` : s.projectName;
    const name = s.title ?? folder ?? s.id.slice(0, 8);
    return {
      id: s.id,
      name,
      folder: folder && folder !== name ? folder : null,
      model: s.modelFamily,
      status: s.status,
      lastAction: statusLine(s, now),
      costUsd: s.capabilities.cost ? s.costUsd : null,
      contextPct: s.contextPct,
      secondsAgo: secondsSince(s.lastActivityAt, now),
      activity: s.activity,
      canApprove: s.capabilities.approve,
      approvalId: s.pendingApproval?.id ?? null,
      moreWaiting: s.pendingApproval?.more ?? 0,
      risk: s.pendingApproval?.risk ?? null,
    };
  });
}
