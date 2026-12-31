import { describe, expect, it } from 'vitest';
import { costBreakdown, costs, sessionDetail, sessions, totals } from './sessions';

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

describe('fixtures/costBreakdown', () => {
  it('the daily trend covers the month, ends with today and sums to the month', () => {
    const d = costBreakdown.daily;
    expect(d).toHaveLength(31);
    expect(cents(d[d.length - 1].usd)).toBe(cents(costs.todayUsd));
    expect(sumCents(d.map((x) => x.usd))).toBe(cents(costs.monthUsd));
    expect(d.every((x) => x.usd >= 0)).toBe(true);
  });

  it('each split sums to its period total', () => {
    const total = { today: costs.todayUsd, week: costs.weekUsd, month: costs.monthUsd };
    for (const period of ['today', 'week', 'month'] as const) {
      const b = costBreakdown[period];
      expect(sumCents(b.byProject.map((x) => x.usd))).toBe(cents(total[period]));
      expect(sumCents(b.byModel.map((x) => x.usd))).toBe(cents(total[period]));
    }
  });
});

describe('fixtures/sessionDetail', () => {
  it('turn costs sum to the session cost and turns are numbered up to the current turn', () => {
    const s = sessions.find((x) => x.id === sessionDetail.sessionId)!;
    expect(sumCents(sessionDetail.turns.map((t) => t.costUsd))).toBe(cents(s.costUsd));
    expect(sessionDetail.turns[sessionDetail.turns.length - 1].index).toBe(s.turn);
    expect(sessionDetail.turns.reduce((a, t) => a + t.outputTokens, 0)).toBe(sessionDetail.usage.output);
    expect(sumCents(sessionDetail.subagents.map((a) => a.costUsd))).toBeLessThanOrEqual(
      cents(sessionDetail.turns[5].costUsd),
    );
  });
});
