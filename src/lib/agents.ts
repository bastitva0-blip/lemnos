import type { Platform } from './platform';

// The one place the UI knows agents by name. Everything else reads the agent id from the session.
interface AgentInfo {
  label: string;
  /** Where the agent's session logs live, as shown to the user. */
  logPath: Record<Platform, string>;
}

export const AGENTS: Record<string, AgentInfo> = {
  'claude-code': {
    label: 'Claude Code',
    logPath: { macos: '~/.claude/projects/', windows: '%USERPROFILE%\\.claude\\projects\\' },
  },
};

export const agentLabel = (id: string) => AGENTS[id]?.label ?? id;

/** "Claude Code" today; joined with "and" as agents are added. */
export const supportedAgents = () => {
  const names = Object.values(AGENTS).map((a) => a.label);
  return names.length > 1 ? `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}` : (names[0] ?? '');
};

export const logPaths = (p: Platform) => Object.values(AGENTS).map((a) => a.logPath[p]);
