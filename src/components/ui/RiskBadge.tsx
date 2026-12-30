export type Risk = 'low' | 'med' | 'high';

export function RiskBadge({ level, reason }: { level: Risk; reason?: string }) {
  const box = level === 'high' ? 'border-fg bg-fg text-bg' : 'border-fg text-fg';
  return (
    <span className="inline-flex items-center gap-2">
      <span className={`rounded-sm border px-1 font-mono text-mono-sm uppercase ${box}`}>{level}</span>
      {reason && <span className="text-small text-fg2">{reason}</span>}
    </span>
  );
}
