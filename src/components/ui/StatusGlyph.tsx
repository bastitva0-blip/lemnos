import type { Status } from '../../lib/types';

const labels: Record<Status, string> = {
  waiting: 'Waiting for approval',
  running: 'Running',
  idle: 'Idle',
  done: 'Done',
  error: 'Error',
};

/** The beacon: a dot on a short post. Lit (with rays) when a session waits for you. */
export function Beacon({ state, size = 16 }: { state: 'idle' | 'running' | 'waiting'; size?: number }) {
  const solid = state !== 'idle';
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" aria-hidden="true" className="shrink-0">
      <line x1="8" y1="9.5" x2="8" y2="15" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
      <circle
        cx="8"
        cy="6"
        r="2.5"
        fill={solid ? 'currentColor' : 'none'}
        stroke="currentColor"
        strokeWidth="1.25"
        className={state === 'running' ? 'animate-pulse-dot' : undefined}
      />
      {state === 'waiting' && (
        <g stroke="currentColor" strokeWidth="1.25" strokeLinecap="round">
          <line x1="3" y1="2" x2="4.6" y2="3.6" />
          <line x1="13" y1="2" x2="11.4" y2="3.6" />
        </g>
      )}
    </svg>
  );
}

export function StatusGlyph({ state, size = 16 }: { state: Status; size?: 8 | 16 }) {
  const label = labels[state];
  if (state === 'waiting') {
    return (
      <span role="img" aria-label={label} className="inline-flex">
        <Beacon state="waiting" size={size} />
      </span>
    );
  }
  const glyph = { running: '●', idle: '○', done: '✓', error: '⊘' }[state];
  return (
    <span
      role="img"
      aria-label={label}
      style={{ fontSize: size, width: size, lineHeight: 1 }}
      className={`inline-flex shrink-0 justify-center ${state === 'running' ? 'animate-pulse-dot' : ''} ${state === 'done' ? 'text-fg2' : ''}`}
    >
      {glyph}
    </span>
  );
}
