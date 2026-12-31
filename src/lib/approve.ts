import { isTauri } from '@tauri-apps/api/core';
import type { SessionRowData } from '../components/ui';
import { decideApproval } from './ipc';
import type { UserInput } from './types';

/** After a decision the next request takes its place; a second click this soon is a double click. */
export const REPEAT_GUARD_MS = 600;
let lastDecision = -Infinity;

/** True if a decision now should go through; records it. */
export function allowDecision(now = Date.now()): boolean {
  if (now - lastDecision < REPEAT_GUARD_MS) return false;
  lastDecision = now;
  return true;
}

/** When each request id was first on screen. */
const firstSeen = new Map<number, number>();

/** Records the requests now on screen. Call from an effect whenever the list changes. */
export function markSeen(ids: (number | null | undefined)[], now = Date.now()) {
  for (const id of ids) if (id != null && !firstSeen.has(id)) firstSeen.set(id, now);
}

/** A keyboard approval only answers a request that has been on screen for the guard time,
 * so a request that just appeared under the shortcut is never approved by it. */
export function seenLongEnough(id: number, now = Date.now()) {
  const t = firstSeen.get(id);
  return t !== undefined && now - t >= REPEAT_GUARD_MS;
}

/** Answers one request by id, ignoring repeats within the guard. No-op outside the app (fixtures). */
export const decideId = (id: number, allow: boolean, via: UserInput) => {
  if (via === 'keyboard' && !seenLongEnough(id)) return;
  if (isTauri() && allowDecision()) void decideApproval(id, allow, via);
};

/** Answers a row's pending request. */
export const decide = (r: SessionRowData, allow: boolean, via: UserInput) => {
  if (r.approvalId !== null) decideId(r.approvalId, allow, via);
};

/** The request Ctrl+Enter / ⌘↩ approves: the first waiting one that is not high risk. */
export const keyboardTarget = (rows: SessionRowData[]) =>
  rows.find((r) => r.status === 'waiting' && r.canApprove && r.approvalId !== null && r.risk?.level !== 'high');
