import { isTauri } from '@tauri-apps/api/core';
import { useEffect, useState } from 'react';
import { Button } from '../components/ui';
import { hooksStatus } from '../lib/ipc';

/** Shown when the approvals hook points to a missing program. Both actions open the preview first. */
export function HookBanner({ onFix }: { onFix: (action: 'install' | 'remove') => void }) {
  const [broken, setBroken] = useState(false);
  useEffect(() => {
    if (!isTauri()) return;
    const check = () =>
      hooksStatus().then(
        (s) => setBroken(!s.programFound),
        () => setBroken(false),
      );
    void check();
    const t = setInterval(check, 60_000);
    return () => clearInterval(t);
  }, []);
  if (!broken) return null;
  return (
    <div role="alert" className="mb-4 flex items-center gap-3 rounded-lg border border-fg px-4 py-3">
      <p className="min-w-0 flex-1 text-small">
        The approvals hook points to a program that no longer exists. Claude Code asks in its terminal until it is
        fixed.
      </p>
      <Button variant="primary" size="popover" onClick={() => onFix('install')}>
        Repair
      </Button>
      <Button size="popover" onClick={() => onFix('remove')}>
        Remove
      </Button>
    </div>
  );
}
