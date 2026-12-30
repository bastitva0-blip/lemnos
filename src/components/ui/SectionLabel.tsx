import type { ReactNode } from 'react';

export function SectionLabel({ children }: { children: ReactNode }) {
  return <h2 className="mb-2 text-label font-medium uppercase text-fg2">{children}</h2>;
}
