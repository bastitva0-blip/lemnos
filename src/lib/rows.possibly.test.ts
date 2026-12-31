import { describe, expect, it } from 'vitest';
import { fixtureSnapshot } from '../fixtures/snapshot';
import { toRows } from './rows';

const now = Date.parse('2026-12-31T12:00:00Z');

describe('possibly waiting', () => {
  it('labels a guessed wait clearly and offers no approval buttons', () => {
    const running = fixtureSnapshot(now).sessions.find((s) => s.status === 'running')!;
    const [row] = toRows([{ ...running, possiblyWaiting: true }], now);
    expect(row.lastAction).toMatch(/^Possibly waiting for approval in the terminal/);
    expect(row.approvalId).toBeNull();
    expect(row.status).toBe('running');
  });

  it('shows how many more requests wait behind the first', () => {
    const s = fixtureSnapshot(now).sessions.find((x) => x.pendingApproval)!;
    const [row] = toRows([{ ...s, pendingApproval: { ...s.pendingApproval!, more: 2 } }], now);
    expect(row.moreWaiting).toBe(2);
  });
});
