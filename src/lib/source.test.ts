import { describe, expect, it } from 'vitest';
import { sourceLabel } from './source';
import { markSeen, seenLongEnough, REPEAT_GUARD_MS } from './approve';

describe('sourceLabel', () => {
  it('names every decision source', () => {
    expect(sourceLabel({ kind: 'user_click' })).toBe('you, by click');
    expect(sourceLabel({ kind: 'user_keyboard' })).toBe('you, by keyboard');
    expect(sourceLabel({ kind: 'pattern', patternId: 'Bash:npm install *' })).toBe('pattern "npm install *"');
    expect(sourceLabel({ kind: 'timeout_fallthrough' })).toBe('no answer in time');
    expect(sourceLabel({ kind: 'app_closed' })).toBe('Lemnos was closed');
  });
});

describe('keyboard approvals', () => {
  it('only answer a request that has been on screen for the guard time', () => {
    const t0 = 5_000_000;
    expect(seenLongEnough(42, t0)).toBe(false);
    markSeen([42, null], t0);
    expect(seenLongEnough(42, t0 + 100)).toBe(false);
    markSeen([42], t0 + 300);
    expect(seenLongEnough(42, t0 + REPEAT_GUARD_MS)).toBe(true);
  });
});
