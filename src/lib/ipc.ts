import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { Session, Snapshot } from './types';

export const getSnapshot = () => invoke<Snapshot>('get_snapshot');
export const getSession = (id: string) => invoke<Session | null>('get_session', { id });
export const rescan = () => invoke<void>('rescan');

export const onSessionsUpdate = (cb: (s: Snapshot) => void): Promise<UnlistenFn> =>
  listen<Snapshot>('sessions:update', (e) => cb(e.payload));
