import { invoke } from '@tauri-apps/api/core';
import { emitTo, listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { HookPlan, HookStatus, SessionDetail, Snapshot } from './types';

export const getSnapshot = () => invoke<Snapshot>('get_snapshot');
export const getSessionDetail = (id: string) => invoke<SessionDetail | null>('get_session_detail', { id });
export const rescan = () => invoke<void>('rescan');
/** Resolves false when the request already timed out or was answered in the terminal. */
export const decideApproval = (id: number, allow: boolean) => invoke<boolean>('decide_approval', { id, allow });
export const hooksStatus = () => invoke<HookStatus>('hooks_status');
export const hooksPreview = (install: boolean) => invoke<HookPlan>('hooks_preview', { install });
/** Writes exactly the previewed text; fails if the file changed since the preview. Returns the backup path. */
export const hooksApply = (install: boolean, after: string) => invoke<string | null>('hooks_apply', { install, after });
export const fitPopover = (height: number) => invoke<void>('fit_popover', { height });
export const openMain = () => invoke<void>('open_main');

export const onSessionsUpdate = (cb: (s: Snapshot) => void): Promise<UnlistenFn> =>
  listen<Snapshot>('sessions:update', (e) => cb(e.payload));

/** Opens the main window on one session (from the popover). */
export const openSession = (id: string) => emitTo('main', 'open-session', id).then(openMain);
export const onOpenSession = (cb: (id: string) => void): Promise<UnlistenFn> =>
  listen<string>('open-session', (e) => cb(e.payload));
