import { describe, expect, it } from 'vitest';
import { fixtureSnapshot } from '../fixtures/snapshot';
import { listState } from './listState';

describe('listState', () => {
  const empty = () => {
    const s = fixtureSnapshot(0);
    return { ...s, sessions: [] };
  };

  it('tells loading, missing logs, empty and populated apart', () => {
    expect(listState(null)).toBe('loading');
    expect(listState(fixtureSnapshot(0))).toBe('list');
    const noLogs = empty();
    noLogs.debug = { ...noLogs.debug, roots: ['/a'], missingRoots: ['/a'] };
    expect(listState(noLogs)).toBe('no-logs');
    const quiet = empty();
    quiet.debug = { ...quiet.debug, roots: ['/a'], missingRoots: [] };
    expect(listState(quiet)).toBe('empty');
  });
});
