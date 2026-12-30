import { sessions, totals } from './fixtures/sessions';
import { showDebug, useFixtures } from './lib/devFlags';
import DebugView from './DebugView';

// Placeholder shell until the real screens land.
export default function App() {
  if (showDebug) return <DebugView />;
  return (
    <main className="flex h-full flex-col items-center justify-center gap-2 bg-bg text-fg">
      <h1 className="text-title font-medium tracking-[-0.02em]">lemnos</h1>
      <p className="text-small text-fg2">The signal fire for your coding agents.</p>
      {useFixtures && (
        <section aria-label="Fixture sessions" className="mt-6 w-[380px] border-t border-line pt-3">
          <p className="text-mono-sm font-mono tabular-nums text-fg2">
            ${totals.todayUsd.toFixed(2)} / ${totals.dailyCapUsd.toFixed(2)} today · {totals.sessions} sessions
          </p>
          <ul className="mt-2">
            {sessions.map((s) => (
              <li key={s.id} className="flex justify-between border-b border-line py-2 text-body">
                <span>
                  {s.project} <span className="text-mono-sm font-mono text-fg2">{s.model}</span>
                </span>
                <span className="font-mono text-mono tabular-nums">
                  {s.status} · ${s.costUsd.toFixed(2)}
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}
    </main>
  );
}
