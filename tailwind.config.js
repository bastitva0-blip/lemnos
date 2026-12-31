// Tailwind v3, pinned. Theme replaces Tailwind's palette entirely.
/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{ts,tsx}'],
  theme: {
    colors: {
      transparent: 'transparent',
      bg: 'var(--bg)',
      s1: 'var(--surface-1)',
      s2: 'var(--surface-2)',
      s3: 'var(--surface-3)',
      line: 'var(--hairline)',
      fg: 'var(--text)',
      fg2: 'var(--text-2)',
      fg3: 'var(--text-3)',
      inv: 'var(--invert-bg)',
      'inv-fg': 'var(--invert-text)',
    },
    fontFamily: {
      sans: ['Inter Tight', '-apple-system', 'system-ui', 'sans-serif'],
      // System symbol fonts last: they supply key glyphs such as ⎋ that Geist Mono lacks.
      mono: ['Geist Mono', 'JetBrains Mono', 'ui-monospace', '-apple-system', 'Segoe UI Symbol', 'monospace'],
    },
    borderRadius: { none: '0', sm: '4px', md: '6px', lg: '8px', full: '9999px' },
    // Type ramp: [size, { lineHeight, letterSpacing? }]
    fontSize: {
      display: ['40px', { lineHeight: '44px', letterSpacing: '-0.02em' }],
      title: ['17px', { lineHeight: '22px' }],
      heading: ['14px', { lineHeight: '20px' }],
      // Inter Tight sets glyphs close; at 13px and below a little tracking keeps "rn" from reading as "m".
      body: ['13px', { lineHeight: '18px', letterSpacing: '0.01em' }],
      small: ['12px', { lineHeight: '16px', letterSpacing: '0.01em' }],
      label: ['11px', { lineHeight: '14px', letterSpacing: '0.06em' }],
      mono: ['12px', { lineHeight: '18px' }],
      'mono-sm': ['11px', { lineHeight: '16px' }],
    },
    boxShadow: { pop: 'var(--shadow-pop)', none: 'none' },
  },
  plugins: [],
};
