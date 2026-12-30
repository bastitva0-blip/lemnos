import { useEffect, useState } from 'react';
import { getSnapshot, onSessionsUpdate, rescan } from './lib/ipc';
import type { Snapshot } from './lib/types';

// Dev-only: the raw snapshot, live, to compare against real sessions.
export default function DebugView() {
  const [snap, setSnap] = useState<Snapshot | null>(null);

  useEffect(() => {
    getSnapshot().then(setSnap);
    const unlisten = onSessionsUpdate(setSnap);
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  return (
    <main className="h-full overflow-auto bg-bg p-6 text-fg">
      <div className="mb-3 flex items-center gap-3">
        <h1 className="text-heading font-semibold">Snapshot</h1>
        <button type="button" className="text-small text-fg2 underline" onClick={() => rescan()}>
          Rescan
        </button>
      </div>
      <pre className="whitespace-pre-wrap font-mono text-mono-sm tabular-nums">
        {snap ? JSON.stringify(snap, null, 2) : 'Loading…'}
      </pre>
    </main>
  );
}
