import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import DebugView from './DebugView';
import Gallery from './Gallery';
import { showDebug, showGallery, viewOverride } from './lib/devFlags';
import MainWindow from './screens/MainWindow';
import Popover from './screens/Popover';
import { useTheme } from './lib/prefs';
import type { Theme } from './lib/types';

const params = new URLSearchParams(window.location.search);
const view = viewOverride ?? (isTauri() ? getCurrentWindow().label : 'main');

const themeParam = import.meta.env.DEV ? (params.get('theme') as Theme | null) : null;

export default function App() {
  useTheme(themeParam ?? undefined);
  if (showDebug) return <DebugView />;
  if (showGallery) return <Gallery />;
  if (view === 'popover') return <Popover />;
  return (
    <MainWindow
      initialSession={import.meta.env.DEV ? params.get('session') : null}
      initialScreen={import.meta.env.DEV ? params.get('screen') : null}
    />
  );
}
