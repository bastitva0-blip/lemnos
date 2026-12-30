import { describe, expect, it } from 'vitest';
import { ago, clock, ctx, tokens, usd, when } from './format';
import { logPaths } from './agents';
import { detectPlatform, shortcut, trayName } from './platform';

describe('format', () => {
  it('formats money, context, time and tokens per the content rules', () => {
    expect(usd(2.14)).toBe('$2.14');
    expect(usd(0.1)).toBe('$0.10');
    expect(ctx(63.6)).toBe('64% ctx');
    expect(ago(12)).toBe('12s ago');
    expect(ago(4 * 60 + 59)).toBe('4m ago');
    expect(ago(2 * 3600)).toBe('2h ago');
    expect(tokens(4100)).toBe('4.1k');
    expect(tokens(4000)).toBe('4k');
    expect(tokens(950)).toBe('950');
  });
});

describe('platform', () => {
  it('detects the OS from WebView user agents', () => {
    expect(detectPlatform('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15')).toBe('macos');
    expect(detectPlatform('Mozilla/5.0 (Windows NT 10.0; Win64; x64) Edg/143.0')).toBe('windows');
  });

  it('renders shortcuts, paths and tray names per platform', () => {
    expect(shortcut('approve', 'macos')).toBe('⌘↩');
    expect(shortcut('approve', 'windows')).toBe('Ctrl+Enter');
    expect(logPaths('windows')).toEqual(['%USERPROFILE%\\.claude\\projects\\']);
    expect(logPaths('macos')).toEqual(['~/.claude/projects/']);
    expect(trayName('windows')).toBe('system tray');
  });
});

describe('when', () => {
  // Local-time dates, so the test passes in any time zone.
  const now = new Date(2026, 11, 30, 10, 0).getTime();
  const at = (y: number, m: number, d: number, h: number, min: number) => new Date(y, m, d, h, min).toISOString();

  it('shows time today, "Yesterday" for yesterday, date otherwise, and the year only when it differs', () => {
    expect(when(at(2026, 11, 30, 9, 5), now)).toBe('9:05 am');
    expect(when(at(2026, 11, 29, 16, 54), now)).toBe('Yesterday, 4:54 pm');
    expect(when(at(2026, 11, 27, 16, 54), now)).toBe('27 Dec, 4:54 pm');
    expect(when(at(2025, 11, 27, 0, 3), now)).toBe('27 Dec 2025, 12:03 am');
    expect(when(null, now)).toBe('—');
  });

  it('crosses month and year boundaries by calendar day', () => {
    const jan1 = new Date(2027, 0, 1, 0, 30).getTime();
    expect(when(at(2026, 11, 31, 23, 59), jan1)).toBe('Yesterday, 11:59 pm');
    expect(clock(new Date(2026, 0, 1, 12, 0))).toBe('12:00 pm');
  });
});
