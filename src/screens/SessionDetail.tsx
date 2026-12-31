import type React from 'react';
import { useEffect, useState } from 'react';
import { isTauri } from '@tauri-apps/api/core';
import { Button, CommandBlock, Kbd, RiskBadge, SectionLabel, StatusGlyph } from '../components/ui';
import { alwaysAllow } from '../lib/ipc';
import { decideId, markSeen } from '../lib/approve';
import { detectPlatform } from '../lib/platform';
import { ago, ctx, tokens, usd, when } from '../lib/format';
import { agentLabel } from '../lib/agents';
import { secondsSince } from '../lib/rows';
import type { PendingApproval, Snapshot, Turn, Usage } from '../lib/types';
import { useSessionDetail } from '../lib/useSnapshot';

function duration(t: Turn): string {
  if (!t.startedAt || !t.endedAt) return '—';
  const s = Math.max(0, Math.round((Date.parse(t.endedAt) - Date.parse(t.startedAt)) / 1000));
  return s < 60 ? `${s}s` : `${Math.floor(s / 60)}m ${s % 60}s`;
}

function Stat({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div>
      <dt className="text-label uppercase text-fg2">{label}</dt>
      <dd className="mt-1 font-mono text-mono tabular-nums">{children}</dd>
    </div>
  );
}

const CACHE_HINT =
  'Cached tokens are context the model already saw, re-used from the prompt cache and billed at a much lower rate than new input.';

function TokenLine({ u }: { u: Usage }) {
  return (
    <p className="flex items-center gap-2 font-mono text-mono-sm tabular-nums text-fg2">
      <span>
        {tokens(u.cacheRead)} cached · {tokens(u.cacheWrite5m + u.cacheWrite1h)} cache write · {tokens(u.output)} out ·{' '}
        {tokens(u.input)} new in
      </span>
      <span
        tabIndex={0}
        role="img"
        aria-label={CACHE_HINT}
        title={CACHE_HINT}
        className="inline-flex h-4 w-4 cursor-help items-center justify-center rounded-full border border-fg2 font-sans text-[10px] leading-none"
      >
        i
      </span>
    </p>
  );
}

function TurnRow({ t, expanded, onToggle }: { t: Turn; expanded: boolean; onToggle: () => void }) {
  const panel = `turn-${t.index}-actions`;
  return (
    <li>
      <button
        type="button"
        aria-expanded={expanded}
        aria-controls={panel}
        onClick={onToggle}
        className="flex w-full items-baseline gap-3 rounded-md px-2 py-2 text-left transition-colors duration-100 ease-out hover:bg-s2"
      >
        <span className="shrink-0 text-heading font-semibold">Turn {t.index}</span>
        <span className="min-w-0 flex-1 truncate text-small text-fg2">
          {t.error && <span className="text-fg underline">Error</span>}
          {t.error && t.prompt ? ' · ' : null}
          {t.prompt ?? (t.error ? null : 'No prompt text')}
        </span>
        <span className="shrink-0 font-mono text-mono-sm tabular-nums text-fg2">
          {duration(t)} · {tokens(t.outputTokens)} out
        </span>
        <span className="w-14 shrink-0 text-right font-mono text-mono tabular-nums">{usd(t.costUsd)}</span>
      </button>
      {expanded && (
        <div id={panel} className="space-y-1 px-2 pb-3">
          {t.error && <p className="text-small text-fg2">{t.error}</p>}
          {t.actions.length === 0 ? (
            <p className="text-small text-fg2">No tool calls.</p>
          ) : (
            <ul className="space-y-1">
              {t.actions.map((a, i) => (
                <li key={i} className="text-small">
                  <span className="text-fg2">{a.label}</span>
                  {a.command && (
                    <code className="mt-0.5 block whitespace-pre-wrap break-all rounded-sm bg-s2 px-2 py-1 font-mono text-mono-sm">
                      {a.command}
                    </code>
                  )}
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </li>
  );
}

const SHELL_TOOLS = ['Bash', 'PowerShell'];

/** Saves an exact rule the user can read, then approves this request. */
function AlwaysAllow({ a, command }: { a: PendingApproval; command: string }) {
  const [text, setText] = useState(command);
  const [anyArgs, setAnyArgs] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const high = a.risk.level === 'high';
  const matcher = anyArgs ? `${text.trim()} *` : text.trim();
  const save = () => {
    if (!isTauri()) return;
    alwaysAllow(a.id, matcher).catch((e: unknown) => setError(String(e)));
  };
  return (
    <details className="border-t border-line pt-3">
      <summary className="cursor-default text-small font-medium">Always allow…</summary>
      <div className="mt-3 space-y-2">
        <label className="block text-small text-fg2">
          Command
          <input
            value={text}
            onChange={(e) => setText(e.target.value)}
            disabled={high}
            className="mt-1 block w-full rounded-md border border-line bg-bg px-2 py-1 font-mono text-mono text-fg"
          />
        </label>
        <label className="flex items-center gap-2 text-small">
          <input type="checkbox" checked={anyArgs} disabled={high} onChange={(e) => setAnyArgs(e.target.checked)} />
          Also allow any arguments after it
        </label>
        <p className="text-small text-fg2">
          Future requests matching <code className="font-mono text-mono-sm text-fg">{matcher}</code> will be approved
          without asking. Chained commands and high-risk requests are always asked.
        </p>
        <span title={high ? "High-risk actions can't be always-allowed" : undefined}>
          <Button disabled={high} onClick={save}>
            Always allow and approve
          </Button>
        </span>
        {error && (
          <p role="alert" className="text-small">
            {error}
          </p>
        )}
      </div>
    </details>
  );
}

function ApprovalPanel({ a }: { a: PendingApproval }) {
  const decide = (allow: boolean) => decideId(a.id, allow, 'click');
  const high = a.risk.level === 'high';
  useEffect(() => markSeen([a.id]), [a.id]);
  useEffect(() => {
    if (high) return; // high risk needs a click
    const mac = detectPlatform() === 'macos';
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Enter' && (mac ? e.metaKey : e.ctrlKey)) decideId(a.id, true, 'keyboard');
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [a.id, high]);
  return (
    <section aria-label="Waiting for approval" className="space-y-3 rounded-lg border border-fg p-4">
      <SectionLabel>Waiting for approval</SectionLabel>
      <p className="text-heading font-semibold">{a.label}</p>
      {a.command && <CommandBlock command={a.command} />}
      {a.filePath && (
        <p className="text-small">
          <span className="text-fg2">File </span>
          <span className="font-mono text-mono-sm">{a.filePath}</span>
        </p>
      )}
      {a.why && (
        <p className="text-small">
          <span className="text-fg2">Why </span>
          {a.why}
        </p>
      )}
      <RiskBadge level={a.risk.level} reason={a.risk.reason} />
      {a.more > 0 && <p className="text-small text-fg2">{a.more} more from this session after this one.</p>}
      <div className="flex items-center gap-2 pt-1">
        <Button variant="primary" onClick={() => decide(true)} hint={high ? undefined : <Kbd action="approve" />}>
          Approve
        </Button>
        <Button variant="secondary" onClick={() => decide(false)}>
          Deny
        </Button>
        <span className="ml-auto text-small text-fg2">If nobody answers, the agent asks in its terminal.</span>
      </div>
      {a.command && SHELL_TOOLS.includes(a.tool) && <AlwaysAllow a={a} command={a.command} />}
    </section>
  );
}

export function SessionDetail({
  id,
  snap,
  now,
  onBack,
  past = false,
}: {
  id: string;
  snap: Snapshot | null;
  now: number;
  onBack: () => void;
  /** Opened from History: may read an older transcript, and goes back there. */
  past?: boolean;
}) {
  const detail = useSessionDetail(id, snap, now, past);
  // Turns the user opened or closed; the rest follow the default (only the latest open).
  const [toggled, setToggled] = useState<Record<number, boolean>>({});

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && onBack();
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onBack]);

  const back = (
    <Button variant="tertiary" onClick={onBack} className="-ml-4">
      {past ? 'Back to history' : 'Back to sessions'}
    </Button>
  );
  if (detail === undefined) return back;
  if (detail === null) {
    return (
      <div>
        {back}
        <p className="mt-6 text-small text-fg2">
          {past
            ? "Transcript no longer available. Claude Code has deleted this session's log; History keeps its summary."
            : 'This session is no longer in the logs.'}
        </p>
      </div>
    );
  }

  const { session: s, turns, subagents } = detail;
  const u = s.usage;
  const hasUsage = u.input + u.output + u.cacheRead + u.cacheWrite5m + u.cacheWrite1h > 0;
  const latest = turns.length ? turns[turns.length - 1].index : -1;
  const isOpen = (i: number, x: Record<number, boolean>) => x[i] ?? i === latest;
  return (
    <div className="space-y-8">
      <div>
        {back}
        <div className="mt-2 flex items-center gap-2">
          <StatusGlyph state={s.status} />
          <h1 className="min-w-0 truncate text-title font-semibold">{s.title ?? s.projectName ?? s.id.slice(0, 8)}</h1>
          {s.modelFamily && <span className="font-mono text-mono-sm text-fg2">{s.modelFamily}</span>}
          <span className="rounded-sm border border-line px-1 text-small text-fg2">{agentLabel(s.agent)}</span>
        </div>
        {s.projectPath && <p className="mt-1 pl-6 font-mono text-mono-sm text-fg2">{s.projectPath}</p>}
      </div>

      {s.pendingApproval && s.capabilities.approve && (
        <ApprovalPanel key={s.pendingApproval.id} a={s.pendingApproval} />
      )}

      <div className="space-y-3 border-y border-line py-4">
        <dl className="grid grid-cols-4 gap-6">
          <Stat label="Cost (API equivalent)">{s.costUsd === null || !s.capabilities.cost ? '—' : usd(s.costUsd)}</Stat>
          <Stat label="Context">{s.contextPct === null ? '—' : ctx(s.contextPct)}</Stat>
          <Stat label="Last activity">{ago(secondsSince(s.lastActivityAt, now))}</Stat>
          <Stat label="Started">{when(s.startedAt, now)}</Stat>
        </dl>
        {hasUsage && <TokenLine u={u} />}
      </div>
      {s.reportedCostUsd !== null && (
        <p className="-mt-6 text-small text-fg2">
          {agentLabel(s.agent)} reports {usd(s.reportedCostUsd)}. Lemnos computes cost from token counts; the two can
          differ for resumed sessions.
        </p>
      )}

      {s.error && (
        <section>
          <SectionLabel>Last error</SectionLabel>
          <p className="rounded-md border border-line px-3 py-2 font-mono text-mono-sm">{s.error}</p>
        </section>
      )}

      {subagents.length > 0 && (
        <section>
          <SectionLabel>Subagents</SectionLabel>
          <ul className="divide-y divide-line">
            {subagents.map((a) => (
              <li key={a.id} className="flex justify-between py-2 pl-6">
                <span className="font-mono text-mono-sm text-fg2">{a.id.slice(0, 12)}</span>
                <span className="font-mono text-mono tabular-nums">{usd(a.costUsd)}</span>
              </li>
            ))}
          </ul>
        </section>
      )}

      <section>
        <SectionLabel>Turns</SectionLabel>
        {turns.length === 0 ? (
          <p className="text-small text-fg2">No turns recorded yet.</p>
        ) : (
          <ol className="-mx-2 divide-y divide-line">
            {[...turns].reverse().map((t) => (
              <TurnRow
                key={t.index}
                t={t}
                expanded={isOpen(t.index, toggled)}
                onToggle={() => setToggled((x) => ({ ...x, [t.index]: !isOpen(t.index, x) }))}
              />
            ))}
          </ol>
        )}
      </section>
    </div>
  );
}
