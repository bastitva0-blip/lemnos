import { describe, expect, it } from 'vitest';
import { fixtureFakeAgentSession, fixtureSnapshot } from '../fixtures/snapshot';
import { keyboardTarget } from './approve';
import { toRows } from './rows';

const now = Date.parse('2026-12-31T12:00:00Z');
const waiting = () => fixtureSnapshot(now).sessions.find((s) => s.pendingApproval)!;

describe('keyboard approval target', () => {
  it('picks a waiting medium-risk request', () => {
    const [row] = toRows([waiting()], now);
    expect(row.approvalId).toBe(1);
    expect(keyboardTarget([row])?.id).toBe(row.id);
  });

  it('never picks a high-risk request or an agent that cannot approve', () => {
    const s = waiting();
    const high = { ...s, pendingApproval: { ...s.pendingApproval!, risk: { level: 'high' as const, reason: 'x' } } };
    expect(keyboardTarget(toRows([high], now))).toBeUndefined();
    expect(keyboardTarget(toRows([fixtureFakeAgentSession(now)], now))).toBeUndefined();
  });
});
