import { isTauri } from '@tauri-apps/api/core';
import type { SessionRowData } from '../components/ui';
import { decideApproval } from './ipc';

/** After a decision the next request takes its place; a second click this soon is a double click. */
export const REPEAT_GUARD_MS = 600;
let lastDecision = -Infinity;

/** True if a decision now should go through; records it. */
export function allowDecision(now = Date.now()): boolean {
  if (now - lastDecision < REPEAT_GUARD_MS) return false;
  lastDecision = now;
  return true;
}

/** Answers one request by id, ignoring repeats within the guard. No-op outside the app (fixtures). */
export const decideId = (id: number, allow: boolean) => {
  if (isTauri() && allowDecision()) void decideApproval(id, allow);
};

/** Answers a row's pending request. */
export const decide = (r: SessionRowData, allow: boolean) => {
  if (r.approvalId !== null) decideId(r.approvalId, allow);
};

/** The request Ctrl+Enter / ⌘↩ approves: the first waiting one that is not high risk. */
export const keyboardTarget = (rows: SessionRowData[]) =>
  rows.find((r) => r.status === 'waiting' && r.canApprove && r.approvalId !== null && r.risk?.level !== 'high');
