import { invoke } from '@tauri-apps/api/core';
import { emitTo, listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  HistoryEntry,
  HookPlan,
  HookStatus,
  Ntfy,
  PastSession,
  Pattern,
  Prefs,
  SessionDetail,
  Snapshot,
  UserInput,
} from './types';

export const getSnapshot = () => invoke<Snapshot>('get_snapshot');
export const getSessionDetail = (id: string) => invoke<SessionDetail | null>('get_session_detail', { id });
export const rescan = () => invoke<void>('rescan');
/** Resolves false when the request already timed out or was answered in the terminal. */
export const decideApproval = (id: number, allow: boolean, via: UserInput) =>
  invoke<boolean>('decide_approval', { id, allow, via });
/** Saves the pattern and approves the request; rejects with the reason if not allowed (e.g. high risk). */
export const alwaysAllow = (id: number, matcher: string) => invoke<void>('always_allow', { id, matcher });
export const listPatterns = () => invoke<Pattern[]>('list_patterns');
export const removePattern = (tool: string, matcher: string) => invoke<void>('remove_pattern', { tool, matcher });
export const approvalHistory = () => invoke<HistoryEntry[]>('approval_history');
export const clearHistory = () => invoke<void>('clear_history');
export const pastSessions = () => invoke<PastSession[]>('past_sessions');
/** Null when the agent has deleted the transcript. */
export const pastSessionDetail = (id: string) => invoke<SessionDetail | null>('past_session_detail', { id });
/** Rejects with curl's message when the alert could not be sent. */
export const ntfyTest = (ntfy: Ntfy) => invoke<void>('ntfy_test', { ntfy });
/** A desktop notification about the newest session; clicking it opens that session. */
export const testNotification = () => invoke<void>('test_notification');
export const getAutostart = () => invoke<boolean>('get_autostart');
export const setAutostart = (enabled: boolean) => invoke<void>('set_autostart', { enabled });
export const firstRunNeeded = () => invoke<boolean>('first_run_needed');
export const firstRunDone = () => invoke<void>('first_run_done');
export const hooksStatus = () => invoke<HookStatus>('hooks_status');
export const hooksPreview = (install: boolean) => invoke<HookPlan>('hooks_preview', { install });
/** Writes exactly the previewed text; fails if the file changed since the preview. Returns the backup path. */
export const hooksApply = (install: boolean, after: string) => invoke<string | null>('hooks_apply', { install, after });
export const getPrefs = () => invoke<Prefs>('get_prefs');
/** Saves settings; resolves with them as stored (values brought into range). */
export const setPrefs = (prefs: Prefs) => invoke<Prefs>('set_prefs', { prefs });
export const onPrefsUpdate = (cb: (p: Prefs) => void): Promise<UnlistenFn> =>
  listen<Prefs>('prefs:update', (e) => cb(e.payload));
/** The tray asks the main window to show a screen. */
export const onNavigate = (cb: (screen: string) => void): Promise<UnlistenFn> =>
  listen<string>('navigate', (e) => cb(e.payload));
export const fitPopover = (height: number) => invoke<void>('fit_popover', { height });
export const openMain = () => invoke<void>('open_main');

export const onSessionsUpdate = (cb: (s: Snapshot) => void): Promise<UnlistenFn> =>
  listen<Snapshot>('sessions:update', (e) => cb(e.payload));

/** Opens the main window on one session (from the popover). */
export const openSession = (id: string) => emitTo('main', 'open-session', id).then(openMain);
export const onOpenSession = (cb: (id: string) => void): Promise<UnlistenFn> =>
  listen<string>('open-session', (e) => cb(e.payload));
