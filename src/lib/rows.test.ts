import { describe, expect, it } from 'vitest';
import { fixtureSnapshot } from '../fixtures/snapshot';
import { toRows } from './rows';
import type { Session } from './types';

const now = Date.parse('2026-12-30T12:00:00Z');
const base = fixtureSnapshot(now).sessions[1];
const session = (over: Partial<Session>): Session => ({ ...base, ...over });

describe('toRows', () => {
  it('names a session by its title and keeps the folder as secondary text', () => {
    const [r] = toRows([session({ title: 'Migrate auth', projectName: 'api', projectPath: '/dev/api' })], now);
    expect(r.name).toBe('Migrate auth');
    expect(r.folder).toBe('api');
  });

  it('adds the parent folder only when two visible sessions share a folder name', () => {
    const rows = toRows(
      [
        session({ id: 'a', title: 'One', projectName: 'code', projectPath: 'C:\\Users\\me\\Desktop\\code' }),
        session({ id: 'b', title: 'Two', projectName: 'code', projectPath: '/home/me/work/code' }),
        session({ id: 'c', title: 'Three', projectName: 'site', projectPath: '/home/me/site' }),
      ],
      now,
    );
    expect(rows.map((r) => r.folder)).toEqual(['code · Desktop', 'code · work', 'site']);
  });

  it('falls back to the folder as the name and does not repeat it', () => {
    const [r] = toRows([session({ title: null, projectName: 'api', projectPath: '/dev/api' })], now);
    expect(r.name).toBe('api');
    expect(r.folder).toBeNull();
  });

  it('replaces the last action of done sessions with how they ended', () => {
    const hourAgo = new Date(now - 3600_000).toISOString();
    const done = (lastTurnError: boolean) =>
      toRows([session({ status: 'done', lastActivityAt: hourAgo, turnCount: 20, lastTurnError })], now)[0].lastAction;
    expect(done(false)).toBe('Finished 1h ago · 20 turns');
    expect(done(true)).toBe('Ended with an error · 20 turns');
    const one = toRows([session({ status: 'done', lastActivityAt: hourAgo, turnCount: 1, lastTurnError: false })], now);
    expect(one[0].lastAction).toBe('Finished 1h ago · 1 turn');
  });
});
