import { detectPlatform, shortcut, type KbdAction, type Platform } from '../../lib/platform';

export function Kbd({ action, platform = detectPlatform() }: { action: KbdAction; platform?: Platform }) {
  return <kbd className="font-mono text-mono-sm font-medium">{shortcut(action, platform)}</kbd>;
}
