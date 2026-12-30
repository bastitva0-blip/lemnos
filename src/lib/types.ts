// Mirrors src-tauri/src/model.rs. Keep the two in step.

export type Status = 'waiting' | 'running' | 'idle' | 'done' | 'error';

export interface Usage {
  input: number;
  output: number;
  cacheRead: number;
  cacheWrite5m: number;
  cacheWrite1h: number;
}

export interface Session {
  id: string;
  agent: string;
  projectPath: string | null;
  projectName: string | null;
  model: string | null;
  modelFamily: string | null;
  status: Status;
  startedAt: string | null;
  lastActivityAt: string | null;
  lastAction: string | null;
  costUsd: number | null;
  reportedCostUsd: number | null;
  contextPct: number | null;
  usage: Usage;
  activity: number[];
  subagents: string[];
  error: string | null;
}

export interface Totals {
  sessions: number;
  waiting: number;
  running: number;
  errors: number;
  todayUsd: number;
  weekUsd: number;
  monthUsd: number;
  incomplete: boolean;
}

export interface DebugInfo {
  roots: string[];
  files: number;
  lines: number;
  skippedLines: number;
}

export interface Snapshot {
  sessions: Session[];
  totals: Totals;
  debug: DebugInfo;
}
