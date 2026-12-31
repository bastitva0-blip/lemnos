import { isTauri } from '@tauri-apps/api/core';
import { useState } from 'react';
import { Button, SectionLabel } from '../components/ui';
import { firstRunDone, setAutostart } from '../lib/ipc';
import type { Snapshot } from '../lib/types';
import { usePrefs } from '../lib/prefs';
import { BillingChoice } from './Preferences';
import { ApprovalsSetup, AutostartToggle } from './Settings';

const STEPS = ['Your sessions', 'Approvals', 'Billing and startup'] as const;

/** Three skippable steps, shown once. Settings can open it again. */
export function FirstRun({ snap, onDone }: { snap: Snapshot | null; onDone: () => void }) {
  const [step, setStep] = useState(0);
  const [autostart, setAuto] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [prefs, savePrefs] = usePrefs();

  const finish = async () => {
    if (isTauri()) {
      try {
        if (autostart) await setAutostart(true);
        await firstRunDone();
      } catch (e) {
        setNote(String(e));
        return;
      }
    }
    onDone();
  };

  const roots = snap?.debug.roots ?? [];
  const missing = new Set(snap?.debug.missingRoots ?? []);
  const found = roots.filter((r) => !missing.has(r));

  return (
    <div className="max-w-2xl space-y-6">
      <div>
        <p className="text-small text-fg2">
          Step {step + 1} of {STEPS.length}
        </p>
        <h1 className="text-title font-semibold">{STEPS[step]}</h1>
      </div>

      {step === 0 && (
        <section className="space-y-2">
          {found.length > 0 ? (
            <>
              <p className="text-body">Lemnos found your Claude Code logs and is following your sessions:</p>
              <ul>
                {found.map((r) => (
                  <li key={r} className="font-mono text-mono-sm">
                    {r}
                  </li>
                ))}
              </ul>
              <p className="text-small text-fg2">
                {snap?.totals.sessions ?? 0} sessions this week. Lemnos only reads these files.
              </p>
            </>
          ) : (
            <p className="text-body">
              No Claude Code logs yet. Run Claude Code once and your sessions appear here; Lemnos only reads them.
            </p>
          )}
        </section>
      )}

      {step === 1 && (
        <section>
          <SectionLabel>Optional</SectionLabel>
          <ApprovalsSetup />
        </section>
      )}

      {step === 2 && (
        <section className="space-y-6">
          {prefs && (
            <div className="space-y-1">
              <BillingChoice value={prefs.billing} onChange={(billing) => savePrefs({ ...prefs, billing })} />
              <p className="text-small text-fg2">Spend caps are optional; set them later in Settings.</p>
            </div>
          )}
          <div className="space-y-2">
            <AutostartToggle value={autostart} onChange={setAuto} />
            <p className="text-small text-fg2">Off by default. You can change it later in Settings.</p>
          </div>
        </section>
      )}

      {note && (
        <p role="alert" className="text-small">
          {note}
        </p>
      )}
      <div className="flex items-center gap-2 border-t border-line pt-4">
        {step > 0 && <Button onClick={() => setStep(step - 1)}>Back</Button>}
        <div className="ml-auto flex gap-2">
          {step < STEPS.length - 1 ? (
            <>
              <Button variant="tertiary" onClick={() => setStep(step + 1)}>
                Skip
              </Button>
              <Button variant="primary" onClick={() => setStep(step + 1)}>
                Next
              </Button>
            </>
          ) : (
            <Button variant="primary" onClick={() => void finish()}>
              Finish
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
