// Adapts the fixture dataset to the IPC shapes, for screens rendered with ?fixtures=1.
import type { PastSession, Session, SessionDetail, Snapshot } from '../lib/types';
import { claudeCodeCapabilities, costBreakdown, costs, fakeAgent, pastOnly, sessionDetail, sessions } from './sessions';

const iso = (secAgo: number, now: number) => new Date(now - secAgo * 1000).toISOString();
const noUsage = { input: 0, output: 0, cacheRead: 0, cacheWrite5m: 0, cacheWrite1h: 0 };

function toSession(s: (typeof sessions)[number], now: number): Session {
  const own = s.id === sessionDetail.sessionId;
  return {
    id: s.id,
    agent: 'claude-code',
    capabilities: claudeCodeCapabilities,
    projectPath: s.projectPath.windows,
    projectName: s.project,
    title: s.title,
    model: null,
    modelFamily: s.model,
    status: s.status,
    startedAt: own ? iso(sessionDetail.startedSecAgo, now) : null,
    lastActivityAt: iso(s.lastActivitySecAgo, now),
    lastAction: s.status === 'error' ? (s.error ?? s.lastAction) : s.lastAction,
    costUsd: s.costUsd,
    reportedCostUsd: null,
    contextPct: s.contextPct,
    usage: own ? sessionDetail.usage : noUsage,
    activity: s.activity,
    subagents: s.id === sessionDetail.sessionId ? sessionDetail.subagents.map((a) => a.id) : [],
    error: s.error ?? null,
    turnCount: s.turn,
    lastTurnError: s.status === 'error',
    pendingApproval: s.approval
      ? {
          id: Number(s.approval.id.replace(/\D/g, '')),
          tool: s.approval.tool,
          label: s.lastAction ?? 'Waiting for approval',
          command: s.approval.command,
          risk: { level: s.approval.risk, reason: s.approval.reason },
          receivedAt: iso(s.lastActivitySecAgo, now),
          why: s.approval.why,
          filePath: null,
          more: 0,
        }
      : null,
    possiblyWaiting: false,
  };
}

/** The waiting fixture session, as if it came from an agent that cannot approve or price. */
export function fixtureFakeAgentSession(now = Date.now()): Session {
  const waiting = sessions.find((s) => s.status === 'waiting')!;
  return { ...toSession(waiting, now), id: 's-fake-agent', agent: fakeAgent.id, capabilities: fakeAgent.capabilities };
}

export function fixtureSnapshot(now = Date.now()): Snapshot {
  // Same order as the app: waiting, error, running, idle, done; newest first within each.
  const rank = { waiting: 0, error: 1, running: 2, idle: 3, done: 4 } as const;
  const list = sessions
    .map((s) => toSession(s, now))
    .sort((a, b) => rank[a.status] - rank[b.status] || Date.parse(b.lastActivityAt!) - Date.parse(a.lastActivityAt!));
  return {
    sessions: list,
    totals: {
      sessions: list.length,
      waiting: list.filter((s) => s.status === 'waiting').length,
      running: list.filter((s) => s.status === 'running').length,
      errors: list.filter((s) => s.status === 'error').length,
      todayUsd: costs.todayUsd,
      weekUsd: costs.weekUsd,
      monthUsd: costs.monthUsd,
      incomplete: false,
    },
    costs: costBreakdown,
    debug: { roots: [], files: 0, lines: 0, skippedLines: 0, missingRoots: [], unreadable: [] },
  };
}

export function fixtureDetail(id: string, now = Date.now()): SessionDetail | null {
  const s = sessions.find((x) => x.id === id);
  if (!s) return null;
  const own = id === sessionDetail.sessionId;
  return {
    session: toSession(s, now),
    turns: own
      ? sessionDetail.turns.map((t) => ({
          index: t.index,
          startedAt: iso(t.startedSecAgo, now),
          endedAt: iso(t.startedSecAgo - t.durationSec, now),
          prompt: t.prompt,
          actions: t.actions.map((a) => ({ label: a.label, command: 'command' in a ? (a.command ?? null) : null })),
          costUsd: t.costUsd,
          outputTokens: t.outputTokens,
          error: 'error' in t ? (t.error ?? null) : null,
        }))
      : [],
    subagents: own ? sessionDetail.subagents : [],
  };
}

/** The History list: every current sample session, then older ones. */
export function fixturePastSessions(now = Date.now()): PastSession[] {
  const current = fixtureSnapshot(now).sessions.map((s, i) => ({
    id: s.id,
    title: s.title,
    projectName: s.projectName,
    modelFamily: s.modelFamily,
    // Most samples have no start time; give each a plausible length.
    startedAt: s.startedAt ?? new Date(Date.parse(s.lastActivityAt!) - (25 + 35 * (i % 4)) * 60_000).toISOString(),
    lastActivityAt: s.lastActivityAt,
    costUsd: s.costUsd,
    status: s.status,
    transcript: `~/.claude/projects/${s.projectName}/${s.id}.jsonl`,
  }));
  const older = pastOnly.map((p) => ({
    id: p.id,
    title: p.title,
    projectName: p.project,
    modelFamily: p.model,
    startedAt: iso(p.daysAgo * 86_400 + p.hours * 3600, now),
    lastActivityAt: iso(p.daysAgo * 86_400, now),
    costUsd: p.usd,
    status: p.status,
    transcript: p.transcript ? `~/.claude/projects/${p.project}/${p.id}.jsonl` : null,
  }));
  return [...current, ...older].sort((a, b) => Date.parse(b.lastActivityAt!) - Date.parse(a.lastActivityAt!));
}

/** A past session's detail: current samples have one; older ones only if their transcript is still there. */
export function fixturePastDetail(id: string, now = Date.now()): SessionDetail | null {
  const current = fixtureDetail(id, now);
  if (current) return current;
  const p = fixturePastSessions(now).find((x) => x.id === id);
  if (!p?.transcript) return null;
  const session: Session = {
    ...fixtureSnapshot(now).sessions[0],
    id: p.id,
    title: p.title,
    projectName: p.projectName,
    modelFamily: p.modelFamily,
    model: null,
    status: p.status,
    startedAt: p.startedAt,
    lastActivityAt: p.lastActivityAt,
    lastAction: null,
    costUsd: p.costUsd,
    reportedCostUsd: null,
    contextPct: null,
    activity: [],
    pendingApproval: null,
    possiblyWaiting: false,
    error: null,
  };
  return { session, turns: [], subagents: [] };
}
