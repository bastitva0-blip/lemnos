import { invoke } from '@tauri-apps/api/core';
import { emitTo, listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { SessionDetail, Snapshot } from './types';

export const getSnapshot = () => invoke<Snapshot>('get_snapshot');
export const getSessionDetail = (id: string) => invoke<SessionDetail | null>('get_session_detail', { id });
export const rescan = () => invoke<void>('rescan');
export const fitPopover = (height: number) => invoke<void>('fit_popover', { height });
export const openMain = () => invoke<void>('open_main');

export const onSessionsUpdate = (cb: (s: Snapshot) => void): Promise<UnlistenFn> =>
  listen<Snapshot>('sessions:update', (e) => cb(e.payload));

/** Opens the main window on one session (from the popover). */
export const openSession = (id: string) => emitTo('main', 'open-session', id).then(openMain);
export const onOpenSession = (cb: (id: string) => void): Promise<UnlistenFn> =>
  listen<string>('open-session', (e) => cb(e.payload));
