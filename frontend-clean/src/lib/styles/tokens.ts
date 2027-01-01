// Design tokens — NEXUS Sampler
// Valores centrais de cores, tipografia, espaçamentos, raios, sombras e animações.

export const colors = {
  // Backgrounds
  bg: '#121214',
  surface: '#1a1a1e',
  surfaceHover: '#222228',
  surfaceActive: '#2a2a32',

  // Borders
  border: '#2a2a32',
  borderFocus: '#4f9cf9',

  // Text
  text: '#e6e6eb',
  textSecondary: '#a1a1aa',
  textMuted: '#71717a',
  textInverse: '#121214',

  // Accent (azul elétrico moderado)
  accent: '#4f9cf9',
  accentHover: '#6fb3f8',
  accentActive: '#3f84e0',

  // Semantic
  success: '#34d399',
  warning: '#fbbf24',
  error: '#f87171',
  info: '#60a5fa',

  // Overlays
  backdrop: 'rgba(18, 18, 20, 0.6)',
} as const;

export const typography = {
  fontFamily: {
    sans: ['Inter', 'system-ui', '-apple-system', 'BlinkMacSystemFont', 'sans-serif'],
    mono: ['ui-monospace', 'SFMono-Regular', 'Menlo', 'monospace'],
  },
  fontSize: {
    xs: ['0.75rem', { lineHeight: '1rem' }],
    sm: ['0.875rem', { lineHeight: '1.25rem' }],
    base: ['1rem', { lineHeight: '1.5rem' }],
    lg: ['1.125rem', { lineHeight: '1.75rem' }],
    xl: ['1.25rem', { lineHeight: '1.75rem' }],
    '2xl': ['1.5rem', { lineHeight: '2rem' }],
  },
  fontWeight: {
    normal: '400',
    medium: '500',
    semibold: '600',
    bold: '700',
  },
} as const;

export const spacing = {
  0: '0',
  1: '0.25rem',
  2: '0.5rem',
  3: '0.75rem',
  4: '1rem',
  5: '1.25rem',
  6: '1.5rem',
  8: '2rem',
  10: '2.5rem',
  12: '3rem',
  16: '4rem',
} as const;

export const radius = {
  sm: '0.25rem',
  md: '0.375rem',
  lg: '0.5rem',
  none: '0',
} as const;

export const shadows = {
  sm: '0 1px 2px 0 rgb(0 0 0 / 0.05)',
  md: '0 4px 6px -1px rgb(0 0 0 / 0.1), 0 2px 4px -2px rgb(0 0 0 / 0.1)',
  lg: '0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1)',
} as const;

export const transitions = {
  fast: '150ms cubic-bezier(0.4, 0, 0.2, 1)',
  normal: '200ms cubic-bezier(0.4, 0, 0.2, 1)',
  slow: '300ms cubic-bezier(0.4, 0, 0.2, 1)',
} as const;

export const zIndex = {
  dropdown: 100,
  modal: 200,
  tooltip: 300,
} as const;

// Exportação agregada para conveniência
export const tokens = {
  colors,
  typography,
  spacing,
  radius,
  shadows,
  transitions,
  zIndex,
} as const;
