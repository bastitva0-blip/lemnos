import type { ReactNode } from 'react';
import { Beacon } from './StatusGlyph';

export function EmptyState({ title, body, action }: { title: string; body: string; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center gap-2 py-12 text-center">
      <span className="text-fg2">
        <Beacon state="idle" size={32} />
      </span>
      <p className="text-heading font-semibold">{title}</p>
      <p className="text-small text-fg2">{body}</p>
      {action}
    </div>
  );
}
