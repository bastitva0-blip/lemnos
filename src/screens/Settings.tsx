import { isTauri } from '@tauri-apps/api/core';
import { useEffect, useState } from 'react';
import { Button, SectionLabel } from '../components/ui';
import { hooksApply, hooksPreview, hooksStatus } from '../lib/ipc';
import type { HookPlan, HookStatus } from '../lib/types';

/** The exact change, line by line, before anything is written. */
function Diff({ plan }: { plan: HookPlan }) {
  return (
    <pre className="max-h-80 overflow-auto rounded-md bg-s2 p-3 font-mono text-mono-sm" aria-label="Changes">
      {plan.diff.map((l, i) => (
        <div key={i} className={l.kind === ' ' ? 'text-fg2' : 'font-semibold'}>
          {l.kind === ' ' ? ' ' : l.kind} {l.text}
        </div>
      ))}
    </pre>
  );
}

function ApprovalsSetup() {
  const [status, setStatus] = useState<HookStatus | null>(null);
  const [plan, setPlan] = useState<{ install: boolean; plan: HookPlan } | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const refresh = () => hooksStatus().then(setStatus, (e: unknown) => setNote(String(e)));
  useEffect(() => {
    if (isTauri()) void refresh();
  }, []);

  const preview = (install: boolean) => {
    setNote(null);
    hooksPreview(install).then(
      (p) => setPlan({ install, plan: p }),
      (e: unknown) => setNote(String(e)),
    );
  };
  const confirm = () => {
    if (!plan) return;
    setBusy(true);
    hooksApply(plan.install, plan.plan.after)
      .then(
        (backup) => {
          setNote(backup ? `Done. The previous file is saved as ${backup}.` : 'Done.');
          setPlan(null);
          return refresh();
        },
        (e: unknown) => setNote(String(e)),
      )
      .finally(() => setBusy(false));
  };

  if (!isTauri()) return <p className="text-small text-fg2">Hook setup is available in the app.</p>;
  const installed = status?.state === 'installed';
  return (
    <div className="space-y-4">
      <p className="max-w-prose text-body">
        Lemnos answers Claude Code permission prompts through a hook in your Claude Code settings. A request waits 30
        seconds in Lemnos; if nobody answers, or Lemnos is not running, Claude Code asks in its terminal as usual.
        Lemnos never approves on its own.
      </p>
      <p className="text-small">
        Status:{' '}
        <span className="font-medium">
          {status === null ? 'Checking…' : installed ? 'Hook installed' : 'Not installed'}
        </span>
      </p>

      {plan === null ? (
        <div className="flex gap-2">
          <Button variant="primary" onClick={() => preview(true)}>
            {installed ? 'Preview update' : 'Preview install'}
          </Button>
          {installed && <Button onClick={() => preview(false)}>Preview removal</Button>}
        </div>
      ) : !plan.plan.changed ? (
        <div className="space-y-2">
          <p className="text-small text-fg2">Nothing to change in {plan.plan.path}.</p>
          <Button onClick={() => setPlan(null)}>Close</Button>
        </div>
      ) : (
        <div className="space-y-3">
          <p className="text-small">
            {plan.install ? 'Lemnos will add these lines to' : 'Lemnos will remove these lines from'}{' '}
            <span className="font-mono text-mono-sm">{plan.plan.path}</span>
            {plan.plan.before !== null && ' and back up the current file first'}.
          </p>
          <Diff plan={plan.plan} />
          {plan.install && plan.plan.otherHooks > 0 && (
            <p className="text-small">
              Other permission hooks are set up ({plan.plan.otherHooks}). They run alongside Lemnos, and how their
              answers combine is not documented.
            </p>
          )}
          <div className="flex gap-2">
            <Button variant="primary" disabled={busy} onClick={confirm}>
              {plan.install ? 'Install hook' : 'Remove hook'}
            </Button>
            <Button onClick={() => setPlan(null)}>Cancel</Button>
          </div>
        </div>
      )}
      {note && (
        <p className="text-small" role="status">
          {note}
        </p>
      )}
      <p className="text-small text-fg2">Remove the hook here before uninstalling Lemnos.</p>
    </div>
  );
}

export function Settings() {
  return (
    <div className="space-y-6">
      <h1 className="text-title font-semibold">Settings</h1>
      <section>
        <SectionLabel>Approvals</SectionLabel>
        <ApprovalsSetup />
      </section>
    </div>
  );
}
