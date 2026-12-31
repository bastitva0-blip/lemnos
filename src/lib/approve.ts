import { isTauri } from '@tauri-apps/api/core';
import type { SessionRowData } from '../components/ui';
import { decideApproval } from './ipc';

/** Answers a row's pending request. No-op outside the app (fixtures). */
export const decide = (r: SessionRowData, allow: boolean) => {
  if (r.approvalId !== null && isTauri()) void decideApproval(r.approvalId, allow);
};

/** The request Ctrl+Enter / ⌘↩ approves: the first waiting one that is not high risk. */
export const keyboardTarget = (rows: SessionRowData[]) =>
  rows.find((r) => r.status === 'waiting' && r.canApprove && r.approvalId !== null && r.risk?.level !== 'high');
