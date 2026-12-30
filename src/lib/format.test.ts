import { describe, expect, it } from 'vitest';
import { ago, ctx, tokens, usd } from './format';
import { detectPlatform, displayPath, shortcut, trayName } from './platform';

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
    expect(displayPath('windows')).toBe('%USERPROFILE%\\.claude\\projects\\');
    expect(displayPath('macos')).toBe('~/.claude/projects/');
    expect(trayName('windows')).toBe('system tray');
  });
});
