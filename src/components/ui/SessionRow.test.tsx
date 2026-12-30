import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { fixtureFakeAgentSession, fixtureSnapshot } from '../../fixtures/snapshot';
import { toRows } from '../../lib/rows';
import { SessionRow } from './SessionRow';

const now = Date.parse('2026-12-30T12:00:00Z');
const render = (row: ReturnType<typeof toRows>[number]) => renderToStaticMarkup(<SessionRow s={row} />);

describe('SessionRow capabilities', () => {
  it('shows Approve and Deny on a waiting session whose agent can approve', () => {
    const waiting = fixtureSnapshot(now).sessions.find((s) => s.status === 'waiting')!;
    const html = render(toRows([waiting], now)[0]);
    expect(html).toContain('Approve');
    expect(html).toContain('Deny');
  });

  it('hides approval controls and cost when the agent lacks those capabilities', () => {
    const [row] = toRows([fixtureFakeAgentSession(now)], now);
    expect(row.canApprove).toBe(false);
    expect(row.costUsd).toBeNull();
    const html = render(row);
    expect(html).not.toContain('Approve');
    expect(html).not.toContain('Deny');
    expect(html).toContain('—');
  });
});
