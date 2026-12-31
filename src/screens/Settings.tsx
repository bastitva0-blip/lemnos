import { isTauri } from '@tauri-apps/api/core';
import { useEffect, useState } from 'react';
import { Button, SectionLabel } from '../components/ui';
import { RiskBadge } from '../components/ui';
import {
  approvalHistory,
  clearHistory,
  ntfyTest,
  testNotification,
  getAutostart,
  hooksApply,
  hooksPreview,
  hooksStatus,
  listPatterns,
  removePattern,
  setAutostart,
} from '../lib/ipc';
import { clock } from '../lib/format';
import type { HistoryEntry, HookPlan, HookStatus, Outcome, Pattern, Snapshot } from '../lib/types';
import { sourceLabel } from '../lib/source';
import { usePrefs } from '../lib/prefs';
import { Alerts, Appearance, Budget, PhoneAlerts, WaitTime } from './Preferences';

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

/** Hook status, preview and install. `start` opens a preview right away (Repair / Remove). */
export function ApprovalsSetup({ start, waitSecs = 30 }: { start?: 'install' | 'remove'; waitSecs?: number }) {
  const [status, setStatus] = useState<HookStatus | null>(null);
  const [plan, setPlan] = useState<{ install: boolean; plan: HookPlan } | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const refresh = () => hooksStatus().then(setStatus, (e: unknown) => setNote(String(e)));
  const preview = (install: boolean) => {
    setNote(null);
    hooksPreview(install).then(
      (p) => setPlan({ install, plan: p }),
      (e: unknown) => setNote(String(e)),
    );
  };
  useEffect(() => {
    if (!isTauri()) return;
    void hooksStatus().then(setStatus, (e: unknown) => setNote(String(e)));
    if (start) {
      const install = start === 'install';
      hooksPreview(install).then(
        (p) => setPlan({ install, plan: p }),
        (e: unknown) => setNote(String(e)),
      );
    }
  }, [start, waitSecs]);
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

  // Sample data outside the app, so screenshots show a real state.
  if (!isTauri())
    return (
      <p className="text-small">
        Status: <span className="font-medium">Approvals hook installed · timeout {waitSecs + 10} s</span>
      </p>
    );
  const installed = status?.state === 'installed';
  return (
    <div className="space-y-4">
      <p className="max-w-prose text-body">
        Lemnos answers Claude Code permission prompts through a hook in your Claude Code settings. A request waits{' '}
        {waitSecs} seconds in Lemnos; if nobody answers, or Lemnos is not running, Claude Code asks in its terminal as
        usual. Lemnos never approves on its own, except for commands you chose to always allow.
      </p>
      <p className="text-small">
        Status:{' '}
        <span className="font-medium">
          {status === null
            ? 'Checking…'
            : !status.programFound
              ? 'Broken: the hook points to a program that no longer exists'
              : installed && !status.timeoutMatches
                ? `Hook installed; its timeout needs updating to ${waitSecs + 10} s`
                : installed
                  ? 'Hook installed'
                  : 'Not installed'}
        </span>
      </p>

      {plan === null ? (
        <div className="flex gap-2">
          <Button variant="primary" onClick={() => preview(true)}>
            {status && !status.programFound ? 'Preview repair' : installed ? 'Preview update' : 'Preview install'}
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

function Patterns({ snap }: { snap: Snapshot | null }) {
  const [list, setList] = useState<Pattern[]>([]);
  const load = () => listPatterns().then(setList, () => setList([]));
  // Re-read when sessions update: a pattern may have been added from a session.
  useEffect(() => {
    if (isTauri()) void load();
  }, [snap]);
  if (list.length === 0) return <p className="text-small text-fg2">No always-allowed commands.</p>;
  return (
    <ul className="divide-y divide-line">
      {list.map((p) => (
        <li key={p.tool + p.matcher} className="flex items-center gap-3 py-2">
          <span className="text-small text-fg2">{p.tool}</span>
          <code className="min-w-0 flex-1 truncate font-mono text-mono">{p.matcher}</code>
          <Button variant="tertiary" onClick={() => removePattern(p.tool, p.matcher).then(load)}>
            Remove
          </Button>
        </li>
      ))}
    </ul>
  );
}

const OUTCOME: Record<Outcome, string> = {
  allowed: 'Approved',
  denied: 'Denied',
  noDecision: 'Asked in terminal',
  autoAllowed: 'Always allowed',
};

function History({ snap }: { snap: Snapshot | null }) {
  const [list, setList] = useState<HistoryEntry[]>([]);
  useEffect(() => {
    if (isTauri()) approvalHistory().then(setList, () => setList([]));
  }, [snap]);
  if (list.length === 0) return <p className="text-small text-fg2">No requests yet.</p>;
  const clear = () => {
    if (confirm('Clear all recent requests? This cannot be undone.')) void clearHistory().then(() => setList([]));
  };
  return (
    <>
      <ul className="divide-y divide-line">
        {list.map((h) => (
          <li key={`${h.decidedAt}-${h.id}`} className="flex items-center gap-3 py-2 text-small">
            <span className="w-16 shrink-0 font-mono text-mono-sm tabular-nums text-fg2">
              {clock(new Date(h.decidedAt))}
            </span>
            <RiskBadge level={h.risk.level} />
            <span className="min-w-0 flex-1 truncate" title={h.command ?? h.label}>
              {h.label}
            </span>
            <span className="shrink-0 text-fg2" title={JSON.stringify(h.source)}>
              {OUTCOME[h.outcome]} · {sourceLabel(h.source)}
            </span>
          </li>
        ))}
      </ul>
      <Button variant="secondary" onClick={clear}>
        Clear history
      </Button>
    </>
  );
}

/** Launch at login: off unless the user turns it on. */
export function AutostartToggle({ value, onChange }: { value: boolean; onChange: (v: boolean) => void }) {
  return (
    <label className="flex items-center gap-2 text-body">
      <input type="checkbox" checked={value} onChange={(e) => onChange(e.target.checked)} />
      Start Lemnos when I log in
    </label>
  );
}

function Autostart() {
  const [on, setOn] = useState<boolean | null>(null);
  const [note, setNote] = useState<string | null>(null);
  useEffect(() => {
    if (isTauri()) getAutostart().then(setOn, () => setOn(false));
  }, []);
  if (!isTauri() || on === null) return null;
  const change = (v: boolean) =>
    setAutostart(v).then(
      () => (setOn(v), setNote(null)),
      (e: unknown) => setNote(String(e)),
    );
  return (
    <div className="space-y-2">
      <AutostartToggle value={on} onChange={change} />
      {note && <p className="text-small">{note}</p>}
    </div>
  );
}

export function Settings({
  snap = null,
  start,
  onShowWelcome,
}: {
  snap?: Snapshot | null;
  /** Opens the hook preview right away (from the broken-hook banner). */
  start?: 'install' | 'remove';
  onShowWelcome?: () => void;
}) {
  const [prefs, save] = usePrefs();
  return (
    <div className="space-y-8">
      <h1 className="text-title font-semibold">Settings</h1>
      <section className="space-y-4">
        <SectionLabel>Approvals</SectionLabel>
        {prefs && <WaitTime prefs={prefs} save={save} />}
        <ApprovalsSetup start={start} waitSecs={prefs?.waitSecs} />
      </section>
      {prefs && (
        <>
          <section className="space-y-3">
            <SectionLabel>Budget</SectionLabel>
            <Budget prefs={prefs} save={save} />
          </section>
          <section className="space-y-3">
            <SectionLabel>Alerts</SectionLabel>
            <Alerts prefs={prefs} save={save} test={isTauri() ? testNotification : undefined} />
          </section>
          <section className="space-y-3">
            <SectionLabel>Phone alerts</SectionLabel>
            <PhoneAlerts prefs={prefs} save={save} test={isTauri() ? ntfyTest : undefined} />
          </section>
          <section className="space-y-3">
            <SectionLabel>Appearance</SectionLabel>
            <Appearance prefs={prefs} save={save} />
          </section>
        </>
      )}
      <section>
        <SectionLabel>Startup</SectionLabel>
        <Autostart />
        {onShowWelcome && (
          <Button variant="tertiary" className="-ml-4 mt-2" onClick={onShowWelcome}>
            Show the welcome steps again
          </Button>
        )}
      </section>
      <section>
        <SectionLabel>Always allowed</SectionLabel>
        <Patterns snap={snap} />
      </section>
      <section>
        <SectionLabel>Recent requests</SectionLabel>
        <History snap={snap} />
      </section>
    </div>
  );
}
