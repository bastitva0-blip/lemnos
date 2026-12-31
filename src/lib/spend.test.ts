import { describe, expect, it } from 'vitest';
import { capState } from './spend';

describe('capState', () => {
  it('says nothing below the warning, then near, then reached', () => {
    expect(capState(7.9, 10, 80)).toBeNull();
    expect(capState(8, 10, 80)).toBe('Near your daily cap');
    expect(capState(10, 10, 80)).toBe('Daily cap reached');
    expect(capState(1, 0, 80)).toBeNull();
  });
});
