import { describe, expect, it } from 'vitest';
import { costs, sessions, totals } from './sessions';

// The fixture header promises internally consistent numbers; screenshots and tests rely on it.
const cents = (n: number) => Math.round(n * 100);
const sumCents = (xs: number[]) => xs.reduce((a, x) => a + cents(x), 0);

describe('fixtures/sessions', () => {
  it('totals match the session list', () => {
    expect(totals.sessions).toBe(sessions.length);
    expect(totals.waiting).toBe(sessions.filter((s) => s.status === 'waiting').length);
    expect(totals.running).toBe(sessions.filter((s) => s.status === 'running').length);
    expect(cents(totals.todayUsd)).toBe(sumCents(sessions.map((s) => s.costUsd)));
    expect(cents(costs.todayUsd)).toBe(cents(totals.todayUsd));
  });

  it('cost by model sums per model and to today', () => {
    for (const { model, usd } of costs.byModel) {
      expect(cents(usd)).toBe(sumCents(sessions.filter((s) => s.model === model).map((s) => s.costUsd)));
    }
    expect(sumCents(costs.byModel.map((m) => m.usd))).toBe(cents(costs.todayUsd));
  });

  it('every session has 60 activity samples and only waiting sessions carry an approval', () => {
    for (const s of sessions) {
      expect(s.activity).toHaveLength(60);
      expect(Boolean(s.approval)).toBe(s.status === 'waiting');
    }
  });
});
