export function ActivityLine({
  samples,
  state = 'live',
  height = 16,
}: {
  samples: number[];
  state?: 'live' | 'idle' | 'error';
  height?: 16 | 20;
}) {
  const max = Math.max(1, ...samples);
  const pad = 1;
  const points = samples.map((v, i) => `${i},${(pad + (height - 2 * pad) * (1 - v / max)).toFixed(2)}`).join(' ');
  return (
    <svg
      viewBox={`0 0 ${Math.max(1, samples.length - 1)} ${height}`}
      preserveAspectRatio="none"
      width="100%"
      height={height}
      aria-hidden="true"
      className={state === 'live' ? 'text-fg' : 'text-fg3'}
    >
      <polyline
        points={points}
        fill="none"
        stroke="currentColor"
        strokeWidth="1"
        vectorEffect="non-scaling-stroke"
        strokeDasharray={state === 'error' ? '1 3' : undefined}
      />
    </svg>
  );
}
