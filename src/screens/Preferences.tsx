import { useState } from 'react';
import { randomTopic } from '../lib/prefs';
import type { Billing, Ntfy, Prefs, Theme } from '../lib/types';
import { Button } from '../components/ui';

type Save = (p: Prefs) => void;

const hhmm = (m: number) => `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`;
const minutes = (v: string) => {
  const [h, m] = v.split(':').map(Number);
  return h * 60 + m;
};

/** Seconds a request waits in Lemnos. Saved when the slider is released. */
export function WaitTime({ prefs, save }: { prefs: Prefs; save: Save }) {
  const [draft, setDraft] = useState<number | null>(null);
  const value = draft ?? prefs.waitSecs;
  const commit = () => {
    if (draft !== null && draft !== prefs.waitSecs) save({ ...prefs, waitSecs: draft });
    setDraft(null);
  };
  return (
    <div className="space-y-1">
      <label className="flex items-center gap-3 text-body">
        Wait in Lemnos for
        <input
          type="range"
          min={10}
          max={300}
          step={5}
          value={value}
          onChange={(e) => setDraft(Number(e.target.value))}
          onPointerUp={commit}
          onKeyUp={commit}
          onBlur={commit}
          aria-valuetext={`${value} seconds`}
        />
        <span className="w-14 font-mono text-mono tabular-nums">{value} s</span>
      </label>
      <p className="max-w-prose text-small text-fg2">
        Then Claude Code asks in its terminal. The hook's own timeout is this plus 10 seconds; after a change, update
        the hook below (you see the change first).
      </p>
    </div>
  );
}

export function Appearance({ prefs, save }: { prefs: Prefs; save: Save }) {
  const options: { id: Theme; label: string }[] = [
    { id: 'system', label: 'System' },
    { id: 'light', label: 'Light' },
    { id: 'dark', label: 'Dark' },
  ];
  return (
    <fieldset className="flex gap-4 text-body">
      <legend className="sr-only">Theme</legend>
      {options.map((o) => (
        <label key={o.id} className="flex items-center gap-2">
          <input
            type="radio"
            name="theme"
            checked={prefs.theme === o.id}
            onChange={() => save({ ...prefs, theme: o.id })}
          />
          {o.label}
        </label>
      ))}
    </fieldset>
  );
}

export function Alerts({ prefs, save, test }: { prefs: Prefs; save: Save; test?: () => Promise<void> }) {
  const q = prefs.quietHours;
  return (
    <div className="space-y-3 text-body">
      <label className="flex items-center gap-2">
        <input
          type="checkbox"
          checked={prefs.pauseAlerts}
          onChange={(e) => save({ ...prefs, pauseAlerts: e.target.checked })}
        />
        Pause alerts
      </label>
      <div className="flex flex-wrap items-center gap-2">
        <label className="flex items-center gap-2">
          <input
            type="checkbox"
            checked={q !== null}
            onChange={(e) => save({ ...prefs, quietHours: e.target.checked ? { start: 22 * 60, end: 8 * 60 } : null })}
          />
          Quiet hours
        </label>
        {q && (
          <>
            <input
              type="time"
              aria-label="Quiet from"
              value={hhmm(q.start)}
              onChange={(e) =>
                e.target.value && save({ ...prefs, quietHours: { ...q, start: minutes(e.target.value) } })
              }
              className="rounded-sm border border-line bg-bg px-1 font-mono text-mono"
            />
            to
            <input
              type="time"
              aria-label="Quiet until"
              value={hhmm(q.end)}
              onChange={(e) => e.target.value && save({ ...prefs, quietHours: { ...q, end: minutes(e.target.value) } })}
              className="rounded-sm border border-line bg-bg px-1 font-mono text-mono"
            />
          </>
        )}
      </div>
      <p className="max-w-prose text-small text-fg2">
        One alert per new permission request, error, finished turn and budget threshold. Alerts show the action and a
        shortened command, never file contents; values that look like secrets are hidden. Alerts missed while paused are
        not shown later. Clicking an alert opens its session.
      </p>
      <Button disabled={!test} onClick={() => void test?.()}>
        Send test notification
      </Button>
    </div>
  );
}

const field = 'rounded-sm border border-line bg-bg px-2 py-1 font-mono text-mono';

/** Phone alerts through ntfy. Text fields save when they lose focus. */
export function PhoneAlerts({
  prefs,
  save,
  test,
}: {
  prefs: Prefs;
  save: Save;
  /** Sends a test alert; missing outside the app. */
  test?: (n: Ntfy) => Promise<void>;
}) {
  const n = prefs.ntfy;
  const [server, setServer] = useState<string | null>(null);
  const [topic, setTopic] = useState<string | null>(null);
  const [result, setResult] = useState<string | null>(null);
  const set = (patch: Partial<Ntfy>) => save({ ...prefs, ntfy: { ...n, ...patch } });
  const draft = { ...n, server: server ?? n.server, topic: topic ?? n.topic };
  return (
    <div className="space-y-3 text-body">
      <label className="flex items-center gap-2">
        <input type="checkbox" checked={n.enabled} onChange={(e) => set({ enabled: e.target.checked })} />
        Send alerts to my phone with ntfy
      </label>
      <div className="grid max-w-xl grid-cols-[auto_1fr_auto] items-center gap-x-3 gap-y-2">
        <label htmlFor="ntfy-server">Server</label>
        <input
          id="ntfy-server"
          value={draft.server}
          onChange={(e) => setServer(e.target.value)}
          onBlur={() => {
            if (server !== null && server !== n.server) set({ server });
            setServer(null);
          }}
          className={field}
        />
        <span />
        <label htmlFor="ntfy-topic">Topic</label>
        <input
          id="ntfy-topic"
          value={draft.topic}
          onChange={(e) => setTopic(e.target.value)}
          onBlur={() => {
            if (topic !== null && topic !== n.topic) set({ topic });
            setTopic(null);
          }}
          className={field}
        />
        <Button variant="tertiary" onClick={() => set({ topic: randomTopic() })}>
          New topic
        </Button>
      </div>
      <div className="flex items-center gap-3">
        <Button
          disabled={!test}
          onClick={() => {
            setResult('Sending…');
            test?.(draft).then(
              () => setResult('Sent. Check your phone.'),
              (e) => setResult(`Couldn't send: ${String(e)}`),
            );
          }}
        >
          Send test
        </Button>
        <span role="status" className="text-small text-fg2">
          {result ?? (test ? null : 'Sending works in the app.')}
        </span>
      </div>
      <p className="max-w-prose text-small text-fg2">
        Alerts are sent to the ntfy server you choose; anyone who knows the topic can read them. Use a long random
        topic.
      </p>
      <p className="max-w-prose text-small text-fg2">
        Subscribe to the topic in the ntfy app. The phone gets the same alerts as the desktop, follows Pause alerts and
        quiet hours, and can't approve or deny anything.
      </p>
    </div>
  );
}

/** How the user pays. Asked in the welcome steps and here. */
export function BillingChoice({ value, onChange }: { value: Billing | null; onChange: (b: Billing) => void }) {
  return (
    <fieldset className="space-y-2 text-body">
      <legend className="pb-1">How do you pay for Claude Code?</legend>
      <label className="flex items-start gap-2">
        <input type="radio" name="billing" checked={value === 'api'} onChange={() => onChange('api')} />
        <span>
          API billing <span className="text-fg2">· you pay per token</span>
        </span>
      </label>
      <label className="flex items-start gap-2">
        <input
          type="radio"
          name="billing"
          checked={value === 'subscription'}
          onChange={() => onChange('subscription')}
        />
        <span>
          Subscription <span className="text-fg2">· Lemnos shows what your usage would cost on the API</span>
        </span>
      </label>
    </fieldset>
  );
}

/** A dollar amount; empty means none. Saved when the field loses focus. */
function MoneyField({
  label,
  value,
  onCommit,
}: {
  label: string;
  value: number | null;
  onCommit: (v: number | null) => void;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const shown = draft ?? (value === null ? '' : String(value));
  const commit = () => {
    if (draft === null) return;
    const n = Number(draft);
    onCommit(draft.trim() === '' || !Number.isFinite(n) || n <= 0 ? null : Math.round(n * 100) / 100);
    setDraft(null);
  };
  return (
    <label className="flex items-center gap-2 text-body">
      <span className="w-40">{label}</span>
      <span className="text-fg2">$</span>
      <input
        inputMode="decimal"
        value={shown}
        placeholder="No cap"
        onChange={(e) => setDraft(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => e.key === 'Enter' && commit()}
        className="w-24 rounded-sm border border-line bg-bg px-2 py-1 font-mono text-mono tabular-nums"
      />
    </label>
  );
}

export function Budget({ prefs, save }: { prefs: Prefs; save: Save }) {
  const estimate = prefs.billing === 'subscription';
  return (
    <div className="space-y-4">
      <BillingChoice value={prefs.billing} onChange={(billing) => save({ ...prefs, billing })} />
      <p className="text-small text-fg2">
        {estimate
          ? 'API-equivalent budget: caps are compared with what your usage would cost on the API.'
          : 'Caps are compared with spend worked out from token counts.'}
      </p>
      <MoneyField
        label="Daily cap"
        value={prefs.dailyCapUsd}
        onCommit={(dailyCapUsd) => save({ ...prefs, dailyCapUsd })}
      />
      <MoneyField
        label="Per-session cap"
        value={prefs.sessionCapUsd}
        onCommit={(sessionCapUsd) => save({ ...prefs, sessionCapUsd })}
      />
      <label className="flex items-center gap-2 text-body">
        <span className="w-40">Warn at</span>
        <input
          type="number"
          min={1}
          max={100}
          value={prefs.warnPct}
          onChange={(e) => save({ ...prefs, warnPct: Math.min(100, Math.max(1, Number(e.target.value) || 80)) })}
          className="w-16 rounded-sm border border-line bg-bg px-2 py-1 font-mono text-mono tabular-nums"
        />
        <span className="text-fg2">% of a cap</span>
      </label>
      <div className="space-y-1">
        <label className="flex items-center gap-2 text-body">
          <input
            type="checkbox"
            checked={prefs.autoDenyAtCap}
            onChange={(e) => save({ ...prefs, autoDenyAtCap: e.target.checked })}
          />
          Deny new permission requests when a cap is reached
        </label>
        <p className="max-w-prose text-small text-fg2">
          Off by default. When on and a cap is reached, Lemnos answers Deny to each new permission request and tells
          Claude Code why. It cannot stop a session: actions Claude Code may already take without asking keep running.
          Raise or clear the cap to stop denying.
        </p>
      </div>
    </div>
  );
}
