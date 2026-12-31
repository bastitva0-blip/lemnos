import { isTauri } from '@tauri-apps/api/core';
import { useEffect, useState } from 'react';
import { fixturePrefs } from '../fixtures/sessions';

import { getPrefs, onPrefsUpdate, setPrefs } from './ipc';
import type { Prefs, Theme } from './types';

/** System follows the OS; Light and Dark pin the tokens through data-theme. */
/** "lemnos-" and 24 random hex characters, like the default the app makes. */
export const randomTopic = () =>
  'lemnos-' + Array.from(crypto.getRandomValues(new Uint8Array(12)), (b) => b.toString(16).padStart(2, '0')).join('');

export function applyTheme(theme: Theme) {
  if (theme === 'system') delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme;
}

// Not devFlags: this module also loads in tests without a window.
const inApp = () => isTauri() && new URLSearchParams(window.location.search).get('fixtures') !== '1';

/** Current settings, kept in step across windows. Outside the app, sample settings kept in memory. */
export function usePrefs(): [Prefs | null, (p: Prefs) => void] {
  const [prefs, setLocal] = useState<Prefs | null>(inApp() ? null : fixturePrefs);
  useEffect(() => {
    if (!inApp()) return;
    void getPrefs().then(setLocal);
    const unlisten = onPrefsUpdate(setLocal);
    return () => {
      void unlisten.then((u) => u());
    };
  }, []);
  const save = (p: Prefs) => {
    setLocal(p);
    if (inApp()) void setPrefs(p).then(setLocal);
  };
  return [prefs, save];
}

/** Applies the theme setting to this window. */
export function useTheme(override?: Theme) {
  const [prefs] = usePrefs();
  const theme = override ?? prefs?.theme ?? 'system';
  useEffect(() => applyTheme(theme), [theme]);
}

/** A subscription makes every figure an API-equivalent estimate. */
export const isEstimate = (p: Prefs | null) => p?.billing === 'subscription';
