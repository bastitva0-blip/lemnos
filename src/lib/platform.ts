export type Platform = 'macos' | 'windows';

// WebView2 and WKWebView both report the OS in the user agent. A dev build can force one with ?platform=.
export function detectPlatform(ua: string = navigator.userAgent): Platform {
  const forced =
    import.meta.env.DEV && typeof window !== 'undefined'
      ? new URLSearchParams(window.location.search).get('platform')
      : null;
  if (forced === 'macos' || forced === 'windows') return forced;
  return /Mac OS X|Macintosh/.test(ua) ? 'macos' : 'windows';
}

export type KbdAction = 'approve' | 'deny' | 'openMain' | 'settings' | 'showPopover';

const shortcuts: Record<KbdAction, Record<Platform, string>> = {
  approve: { macos: '⌘↩', windows: 'Ctrl+Enter' },
  deny: { macos: '⎋', windows: 'Esc' },
  openMain: { macos: '⌘0', windows: 'Ctrl+0' },
  settings: { macos: '⌘,', windows: 'Ctrl+,' },
  showPopover: { macos: '⌥⌘L', windows: 'Ctrl+Alt+L' },
};

export const shortcut = (action: KbdAction, p: Platform) => shortcuts[action][p];

export const displayPath = (p: Platform) =>
  p === 'macos' ? '~/.claude/projects/' : '%USERPROFILE%\\.claude\\projects\\';

export const trayName = (p: Platform) => (p === 'macos' ? 'menu bar' : 'system tray');
