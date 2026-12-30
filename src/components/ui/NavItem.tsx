import type { ReactNode } from 'react';

export function NavItem({
  children,
  selected = false,
  count,
  invertCount = false,
  onClick,
}: {
  children: ReactNode;
  selected?: boolean;
  count?: number;
  invertCount?: boolean;
  onClick?: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-current={selected ? 'page' : undefined}
      className={`flex h-7 w-full items-center justify-between rounded-md px-2 text-body transition-colors duration-100 ease-out ${selected ? 'bg-s3 text-fg' : 'text-fg2 hover:bg-s3 hover:text-fg'}`}
    >
      <span>{children}</span>
      {count !== undefined && count > 0 && (
        <span
          className={`font-mono text-mono-sm tabular-nums ${invertCount ? 'rounded-full bg-fg px-1.5 text-bg' : ''}`}
        >
          {count}
        </span>
      )}
    </button>
  );
}
