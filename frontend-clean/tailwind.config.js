/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{html,js,svelte,ts}'],
  theme: {
    extend: {
      colors: {
        nexus: {
          bg: 'rgb(var(--color-nexus-bg) / <alpha-value>)',
          surface: 'rgb(var(--color-nexus-surface) / <alpha-value>)',
          'surface-hover': 'rgb(var(--color-nexus-surface-hover) / <alpha-value>)',
          'surface-active': 'rgb(var(--color-nexus-surface-active) / <alpha-value>)',
          border: 'rgb(var(--color-nexus-border) / <alpha-value>)',
          'border-focus': 'rgb(var(--color-nexus-border-focus) / <alpha-value>)',
          text: 'rgb(var(--color-nexus-text) / <alpha-value>)',
          'text-secondary': 'rgb(var(--color-nexus-text-secondary) / <alpha-value>)',
          'text-muted': 'rgb(var(--color-nexus-text-muted) / <alpha-value>)',
          accent: 'rgb(var(--color-nexus-accent) / <alpha-value>)',
          'accent-hover': 'rgb(var(--color-nexus-accent-hover) / <alpha-value>)',
          'accent-active': 'rgb(var(--color-nexus-accent-active) / <alpha-value>)',
          success: 'rgb(var(--color-nexus-success) / <alpha-value>)',
          warning: 'rgb(var(--color-nexus-warning) / <alpha-value>)',
          error: 'rgb(var(--color-nexus-error) / <alpha-value>)',
          info: 'rgb(var(--color-nexus-info) / <alpha-value>)',
        },
      },
      fontFamily: {
        sans: ['var(--font-nexus-sans)'],
        mono: ['var(--font-nexus-mono)'],
      },
      borderRadius: {
        sm: 'var(--radius-nexus-sm)',
        md: 'var(--radius-nexus-md)',
        lg: 'var(--radius-nexus-lg)',
        none: 'var(--radius-nexus-none)',
      },
      boxShadow: {
        sm: 'var(--shadow-nexus-sm)',
        md: 'var(--shadow-nexus-md)',
        lg: 'var(--shadow-nexus-lg)',
      },
      transitionDuration: {
        fast: '150ms',
        normal: '200ms',
        slow: '300ms',
      },
      transitionTimingFunction: {
        nexus: 'cubic-bezier(0.4, 0, 0.2, 1)',
      },
      zIndex: {
        dropdown: '100',
        modal: '200',
        tooltip: '300',
      },
    },
  },
  plugins: [],
}
