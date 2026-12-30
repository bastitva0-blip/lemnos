/**
 * Shared sample dataset for Lemnos.
 * Use for: UI development (?fixtures=1), component gallery, tests, README/launch screenshots.
 * Do NOT inline other sample numbers anywhere. If a screen needs more data, add it here.
 * Values are internally consistent: totals below must equal the sum of sessions.
 */

export type Status = 'waiting' | 'running' | 'idle' | 'done' | 'error';
export type Risk = 'low' | 'med' | 'high';

export interface FixtureSession {
  id: string;
  project: string;
  projectPath: { windows: string; macos: string };
  model: 'Opus' | 'Sonnet' | 'Haiku';
  status: Status;
  lastAction: string;
  costUsd: number;
  contextPct: number;
  lastActivitySecAgo: number;
  turn: number;
  /** tokens/sec samples for the activity line, oldest → newest, 60 points */
  activity: number[];
  error?: string;
  approval?: {
    id: string;
    tool: 'Bash' | 'Edit' | 'Write';
    command: string;
    risk: Risk;
    reason: string;
    why: string;
    filesTouched: { path: string; added: number; removed: number }[];
  };
}

const wave = (base: number, amp: number, seed: number) =>
  Array.from({ length: 60 }, (_, i) =>
    Math.max(0, Math.round(base + amp * Math.sin((i + seed) / 4) + amp * 0.4 * Math.sin((i + seed) / 1.7))),
  );
const flat = (v = 0) => Array.from({ length: 60 }, () => v);

export const sessions: FixtureSession[] = [
  {
    id: 's-api-refactor',
    project: 'api-refactor',
    projectPath: { windows: 'C:\\dev\\api-refactor', macos: '~/dev/api-refactor' },
    model: 'Opus',
    status: 'waiting',
    lastAction: 'Waiting for approval',
    costUsd: 2.14,
    contextPct: 64,
    lastActivitySecAgo: 12,
    turn: 11,
    activity: flat(0),
    approval: {
      id: 'a-001',
      tool: 'Bash',
      command: 'rm -rf dist/ && tsc --noEmit',
      risk: 'med',
      reason: 'Deletes files in dist/ (build output)',
      why: 'Clearing the old build before type-checking so stale files in dist/ do not hide errors.',
      filesTouched: [
        { path: 'src/routes/users.ts', added: 42, removed: 18 },
        { path: 'src/routes/orders.ts', added: 27, removed: 9 },
        { path: 'src/lib/http.ts', added: 6, removed: 2 },
      ],
    },
  },
  {
    id: 's-auth-migration',
    project: 'auth-migration',
    projectPath: { windows: 'C:\\dev\\auth-migration', macos: '~/dev/auth-migration' },
    model: 'Sonnet',
    status: 'running',
    lastAction: 'Editing src/auth/jwt.ts',
    costUsd: 1.42,
    contextPct: 48,
    lastActivitySecAgo: 8,
    turn: 7,
    activity: wave(38, 14, 3),
  },
  {
    id: 's-billing-webhook',
    project: 'billing-webhook',
    projectPath: { windows: 'C:\\dev\\billing-webhook', macos: '~/dev/billing-webhook' },
    model: 'Opus',
    status: 'running',
    lastAction: 'Running vitest webhooks.spec.ts',
    costUsd: 0.94,
    contextPct: 51,
    lastActivitySecAgo: 21,
    turn: 5,
    activity: wave(22, 9, 17),
  },
  {
    id: 's-docs-sync',
    project: 'docs-sync',
    projectPath: { windows: 'C:\\dev\\docs-sync', macos: '~/dev/docs-sync' },
    model: 'Haiku',
    status: 'idle',
    lastAction: 'Waiting for next prompt',
    costUsd: 0.18,
    contextPct: 19,
    lastActivitySecAgo: 14 * 60,
    turn: 3,
    activity: flat(0),
  },
  {
    id: 's-legacy-parser',
    project: 'legacy-parser',
    projectPath: { windows: 'C:\\dev\\legacy-parser', macos: '~/dev/legacy-parser' },
    model: 'Sonnet',
    status: 'error',
    lastAction: 'Exit 1 on cargo test',
    costUsd: 0.14,
    contextPct: 42,
    lastActivitySecAgo: 3 * 60,
    turn: 4,
    activity: flat(0),
    error: 'cargo test failed: 2 tests failed in parser::tests',
  },
];

export const totals = {
  sessions: 5,
  waiting: 1,
  running: 2,
  todayUsd: 4.82, // 2.14 + 1.42 + 0.94 + 0.18 + 0.14
  dailyCapUsd: 15.0,
  sessionsDiscovered: 14,
} as const;

export const costs = {
  todayUsd: 4.82,
  weekUsd: 31.6,
  monthUsd: 118.4,
  apiEquivalentMonthUsd: 118.4,
  byModel: [
    { model: 'Opus', usd: 3.08 },
    { model: 'Sonnet', usd: 1.56 },
    { model: 'Haiku', usd: 0.18 },
  ],
} as const;

/** Turn history for the session detail screen. Turn costs sum to the session's costUsd. */
export const sessionDetail = {
  sessionId: 's-auth-migration',
  turns: [
    {
      index: 1,
      startedSecAgo: 3120,
      durationSec: 95,
      costUsd: 0.12,
      outputTokens: 2100,
      actions: ['Reading src/auth/session.ts', 'Searching files'],
    },
    {
      index: 2,
      startedSecAgo: 2860,
      durationSec: 210,
      costUsd: 0.18,
      outputTokens: 3400,
      actions: ['Editing src/auth/session.ts', 'Running npm test'],
    },
    {
      index: 3,
      startedSecAgo: 2410,
      durationSec: 60,
      costUsd: 0.09,
      outputTokens: 1300,
      actions: ['Running npm test'],
      error: 'Failed: Running npm test',
    },
    {
      index: 4,
      startedSecAgo: 2200,
      durationSec: 380,
      costUsd: 0.31,
      outputTokens: 6200,
      actions: ['Reading src/auth/jwt.ts', 'Editing src/auth/jwt.ts', 'Running npm test'],
    },
    {
      index: 5,
      startedSecAgo: 1500,
      durationSec: 240,
      costUsd: 0.22,
      outputTokens: 4100,
      actions: ['Editing src/auth/middleware.ts', 'Running npm run lint'],
    },
    {
      index: 6,
      startedSecAgo: 900,
      durationSec: 320,
      costUsd: 0.27,
      outputTokens: 5000,
      actions: ['Running a subagent', 'Editing docs/auth.md'],
    },
    {
      index: 7,
      startedSecAgo: 180,
      durationSec: 172,
      costUsd: 0.23,
      outputTokens: 3900,
      actions: ['Reading src/auth/jwt.ts', 'Editing src/auth/jwt.ts'],
    },
  ],
  /** Subagent cost is part of the turn that ran it (turn 6). */
  subagents: [{ id: 'a3f9c2e1', costUsd: 0.11 }],
};
