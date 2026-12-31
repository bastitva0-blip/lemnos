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
  /** Session title as the logs give it (user-set, agent-generated, or first prompt). */
  title: string;
  projectPath: { windows: string; macos: string };
  model: 'Fable' | 'Opus' | 'Sonnet' | 'Haiku';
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
    title: 'Split the API client into modules',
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
    title: 'Migrate auth to the new token service',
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
    title: 'Handle refund webhooks',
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
    title: 'Sync the docs with the new endpoints',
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
    title: 'Port the legacy parser to Rust',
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
  {
    id: 's-raytracer',
    project: 'tiny-raytracer',
    title: 'Add BVH acceleration to the ray tracer',
    projectPath: { windows: 'C:\\dev\\tiny-raytracer', macos: '~/dev/tiny-raytracer' },
    model: 'Fable',
    status: 'waiting',
    lastAction: 'Running git push',
    costUsd: 1.86,
    contextPct: 57,
    lastActivitySecAgo: 41,
    turn: 9,
    activity: flat(0),
    approval: {
      id: 'a-002',
      tool: 'Bash',
      command: 'git push --force origin feature/bvh',
      risk: 'high',
      reason: 'Rewrites or discards git history',
      why: 'Rebased onto main to squash the WIP commits; the branch needs a force push.',
      filesTouched: [],
    },
  },
  {
    id: 's-pixel-synth',
    project: 'pixel-synth',
    title: 'Build a WebAudio synth with a step sequencer',
    projectPath: { windows: 'C:\\dev\\pixel-synth', macos: '~/dev/pixel-synth' },
    model: 'Opus',
    status: 'running',
    lastAction: 'Editing src/audio/sequencer.ts',
    costUsd: 3.27,
    contextPct: 71,
    lastActivitySecAgo: 3,
    turn: 14,
    activity: wave(55, 20, 9),
  },
  {
    id: 's-geo-tiles',
    project: 'geo-tiles',
    title: 'Speed up vector tile rendering',
    projectPath: { windows: 'C:\\dev\\geo-tiles', macos: '~/dev/geo-tiles' },
    model: 'Sonnet',
    status: 'running',
    lastAction: 'Running cargo bench --bench tiles',
    costUsd: 0.88,
    contextPct: 33,
    lastActivitySecAgo: 15,
    turn: 6,
    activity: wave(30, 12, 5),
  },
  {
    id: 's-forge-cli',
    project: 'forge-cli',
    title: 'Add shell completions to the CLI',
    projectPath: { windows: 'C:\\dev\\forge-cli', macos: '~/dev/forge-cli' },
    model: 'Haiku',
    status: 'done',
    lastAction: 'Editing completions/forge.zsh',
    costUsd: 0.21,
    contextPct: 12,
    lastActivitySecAgo: 2 * 3600,
    turn: 4,
    activity: flat(0),
  },
];

export const totals = {
  sessions: 9,
  waiting: 2,
  running: 4,
  todayUsd: 11.04, // 2.14 + 1.42 + 0.94 + 0.18 + 0.14 + 1.86 + 3.27 + 0.88 + 0.21
  dailyCapUsd: 15.0,
  sessionsDiscovered: 14,
} as const;

export const costs = {
  todayUsd: 11.04,
  weekUsd: 58.9,
  monthUsd: 214.6,
  apiEquivalentMonthUsd: 214.6,
  byModel: [
    { model: 'Fable', usd: 1.86 },
    { model: 'Opus', usd: 6.35 },
    { model: 'Sonnet', usd: 2.44 },
    { model: 'Haiku', usd: 0.39 },
  ],
} as const;

/** Spend by project and model for the Costs screen. Each list sums to the period's total. */
export const costBreakdown = {
  today: {
    byProject: sessions.map((s) => ({ name: s.project, usd: s.costUsd })).sort((a, b) => b.usd - a.usd),
    byModel: [...costs.byModel].sort((a, b) => b.usd - a.usd).map((m) => ({ name: m.model, usd: m.usd })),
  },
  week: {
    byProject: [
      { name: 'pixel-synth', usd: 14.2 },
      { name: 'api-refactor', usd: 12.85 },
      { name: 'auth-migration', usd: 9.6 },
      { name: 'tiny-raytracer', usd: 8.45 },
      { name: 'billing-webhook', usd: 6.3 },
      { name: 'geo-tiles', usd: 4.1 },
      { name: 'docs-sync', usd: 1.9 },
      { name: 'legacy-parser', usd: 1.15 },
      { name: 'forge-cli', usd: 0.35 },
    ],
    byModel: [
      { name: 'Opus', usd: 34.1 },
      { name: 'Sonnet', usd: 14.85 },
      { name: 'Fable', usd: 8.45 },
      { name: 'Haiku', usd: 1.5 },
    ],
  },
  month: {
    byProject: [
      { name: 'pixel-synth', usd: 52.4 },
      { name: 'api-refactor', usd: 47.3 },
      { name: 'auth-migration', usd: 38.15 },
      { name: 'tiny-raytracer', usd: 24.9 },
      { name: 'billing-webhook', usd: 21.75 },
      { name: 'geo-tiles', usd: 14.6 },
      { name: 'legacy-parser', usd: 8.2 },
      { name: 'docs-sync', usd: 5.1 },
      { name: 'forge-cli', usd: 2.2 },
    ],
    byModel: [
      { name: 'Opus', usd: 121.45 },
      { name: 'Sonnet', usd: 61.1 },
      { name: 'Fable', usd: 24.9 },
      { name: 'Haiku', usd: 7.15 },
    ],
  },
  unpricedModels: [] as string[],
  daily: monthDays(),
};

/** December 1 to 31: today last at today's total; the earlier days share the rest of the month. */
function monthDays() {
  const days = 31;
  const rest = Math.round((costs.monthUsd - costs.todayUsd) * 100);
  const weights = Array.from({ length: days - 1 }, (_, i) => {
    const weekend = [5, 6].includes((i + 1) % 7) ? 0.35 : 1; // Dec 1 2026 is a Tuesday
    return weekend * (6 + 3 * Math.sin(i / 2.3) + 2 * Math.sin(i / 0.9));
  });
  const total = weights.reduce((a, w) => a + w, 0);
  const cents = weights.map((w) => Math.round((w / total) * rest));
  cents[cents.length - 1] += rest - cents.reduce((a, c) => a + c, 0);
  return [...cents, Math.round(costs.todayUsd * 100)].map((c, i) => ({
    date: `2026-12-${String(i + 1).padStart(2, '0')}`,
    usd: c / 100,
  }));
}

/** Sample settings: subscription billing with a daily cap, so the spend bar shows. */
export const fixturePrefs = {
  waitSecs: 30,
  theme: 'system' as const,
  pauseAlerts: false,
  quietHours: { start: 22 * 60, end: 8 * 60 },
  billing: 'subscription' as const,
  dailyCapUsd: totals.dailyCapUsd,
  sessionCapUsd: 5,
  warnPct: 80,
  autoDenyAtCap: false,
  ntfy: { enabled: true, server: 'https://ntfy.sh', topic: 'lemnos-7f3a9c2e41b8d06e5a1c4f92' },
};

/** Older sessions for the History screen; most transcripts are gone, as Claude Code prunes old logs. */
export const pastOnly = [
  {
    id: 'p-csv-import',
    title: 'Stream large CSV imports',
    project: 'billing-webhook',
    model: 'Sonnet',
    daysAgo: 3,
    hours: 2.1,
    usd: 4.12,
    status: 'done',
    transcript: true,
  },
  {
    id: 'p-dark-mode',
    title: 'Dark mode for the dashboard',
    project: 'pixel-synth',
    model: 'Opus',
    daysAgo: 6,
    hours: 3.4,
    usd: 9.8,
    status: 'done',
    transcript: true,
  },
  {
    id: 'p-flaky-e2e',
    title: 'Find the flaky checkout test',
    project: 'api-refactor',
    model: 'Sonnet',
    daysAgo: 9,
    hours: 1.2,
    usd: 2.35,
    status: 'error',
    transcript: false,
  },
  {
    id: 'p-i18n',
    title: 'Extract strings for translation',
    project: 'docs-sync',
    model: 'Haiku',
    daysAgo: 14,
    hours: 0.8,
    usd: 0.41,
    status: 'done',
    transcript: false,
  },
  {
    id: 'p-rate-limit',
    title: 'Rate limiter for the public API',
    project: 'auth-migration',
    model: 'Opus',
    daysAgo: 21,
    hours: 4.6,
    usd: 12.7,
    status: 'done',
    transcript: false,
  },
  {
    id: 'p-wasm',
    title: 'Compile the parser to WebAssembly',
    project: 'legacy-parser',
    model: 'Fable',
    daysAgo: 33,
    hours: 2.9,
    usd: 7.05,
    status: 'idle',
    transcript: false,
  },
  {
    id: 'p-tiles-v1',
    title: 'First cut of vector tiles',
    project: 'geo-tiles',
    model: 'Sonnet',
    daysAgo: 47,
    hours: 5.2,
    usd: 6.6,
    status: 'done',
    transcript: false,
  },
] as const;

/** Turn history for the session detail screen. Turn costs sum to the session's costUsd. */
export const sessionDetail = {
  sessionId: 's-auth-migration',
  startedSecAgo: 3120,
  /** Session token totals; output equals the sum of turn output tokens. */
  usage: { input: 302, output: 26000, cacheRead: 2_790_000, cacheWrite5m: 92_000, cacheWrite1h: 200_000 },
  turns: [
    {
      index: 1,
      startedSecAgo: 3120,
      durationSec: 95,
      costUsd: 0.12,
      outputTokens: 2100,
      prompt: 'Look at how sessions are stored today and list what touches them',
      actions: [{ label: 'Reading src/auth/session.ts' }, { label: 'Searching' }],
    },
    {
      index: 2,
      startedSecAgo: 2860,
      durationSec: 210,
      costUsd: 0.18,
      outputTokens: 3400,
      prompt: 'Move session storage behind an interface',
      actions: [
        { label: 'Editing src/auth/session.ts' },
        { label: 'Running npm test', command: 'npm test -- src/auth' },
      ],
    },
    {
      index: 3,
      startedSecAgo: 2410,
      durationSec: 60,
      costUsd: 0.09,
      outputTokens: 1300,
      prompt: 'Run the tests again',
      actions: [{ label: 'Running npm test', command: 'npm test -- src/auth' }],
      error: 'Failed: Running npm test',
    },
    {
      index: 4,
      startedSecAgo: 2200,
      durationSec: 380,
      costUsd: 0.31,
      outputTokens: 6200,
      prompt: 'Fix the failing token expiry test, the clock is mocked wrong',
      actions: [
        { label: 'Reading src/auth/jwt.ts' },
        { label: 'Editing src/auth/jwt.ts' },
        { label: 'Running npm test', command: 'npm test -- src/auth' },
      ],
    },
    {
      index: 5,
      startedSecAgo: 1500,
      durationSec: 240,
      costUsd: 0.22,
      outputTokens: 4100,
      prompt: 'Wire the middleware to the new token service',
      actions: [
        { label: 'Editing src/auth/middleware.ts' },
        { label: 'Running npm run lint', command: 'cd C:\\dev\\auth-migration && npm run lint -- --fix' },
      ],
    },
    {
      index: 6,
      startedSecAgo: 900,
      durationSec: 320,
      costUsd: 0.27,
      outputTokens: 5000,
      prompt: 'Have a subagent update the auth docs',
      actions: [{ label: 'Running a subagent' }, { label: 'Editing docs/auth.md' }],
    },
    {
      index: 7,
      startedSecAgo: 180,
      durationSec: 172,
      costUsd: 0.23,
      outputTokens: 3900,
      prompt: 'Refresh tokens five minutes before they expire',
      actions: [
        { label: 'Reading src/auth/jwt.ts' },
        { label: 'Editing src/auth/jwt.ts' },
        { label: 'Running npx vitest', command: 'npx vitest run src/auth/jwt.test.ts --reporter=dot' },
      ],
    },
  ],
  /** Subagent cost is part of the turn that ran it (turn 6). */
  subagents: [{ id: 'a3f9c2e1', costUsd: 0.11 }],
};

/** Capabilities the Claude Code fixtures assume: approvals on, as in v1. */
export const claudeCodeCapabilities = { monitor: true, cost: true, approve: true, sendMessage: false };

/** A made-up second agent that can only be monitored, for tests of capability checks. */
export const fakeAgent = {
  id: 'fake-agent',
  capabilities: { monitor: true, cost: false, approve: false, sendMessage: false },
};
