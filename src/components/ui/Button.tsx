import type { ButtonHTMLAttributes, ReactNode } from 'react';

type Props = ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: 'primary' | 'secondary' | 'tertiary';
  size?: 'popover' | 'window';
  hint?: ReactNode;
};

const variants = {
  primary: 'bg-fg text-bg',
  secondary: 'border border-fg text-fg',
  tertiary: 'text-fg2 hover:text-fg',
};

export function Button({ variant = 'secondary', size = 'window', hint, className = '', children, ...rest }: Props) {
  const height = size === 'popover' ? 'h-7 px-3' : 'h-8 px-4';
  return (
    <button
      type="button"
      className={`inline-flex items-center gap-2 rounded-md text-body font-medium transition-opacity duration-100 ease-out disabled:text-fg3 disabled:border-fg3 ${height} ${variants[variant]} ${className}`}
      {...rest}
    >
      {children}
      {/* On a filled button the hint shares the label colour; text-2 would fail contrast there. */}
      {hint && <span className={variant === 'primary' ? '' : 'text-fg2'}>{hint}</span>}
    </button>
  );
}
