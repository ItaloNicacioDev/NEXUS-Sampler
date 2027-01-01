<script lang="ts">
  interface Props {
    variant?: 'secondary' | 'ghost';
    size?: 'sm' | 'md' | 'lg';
    disabled?: boolean;
    label?: string;
    onClick?: () => void;
    icon?: string; // SVG path ou nome do ícone
  }

  let {
    variant = 'secondary',
    size = 'md',
    disabled = false,
    label = '',
    onClick,
    icon,
  }: Props = $props();

  const classes = $derived(
    `nexus-btn-base nexus-btn-${variant} ${size === 'sm' ? 'px-2 py-1 text-xs' : size === 'lg' ? 'px-4 py-2 text-base' : 'px-3 py-1.5 text-sm'} ${disabled ? 'opacity-50 cursor-not-allowed' : ''}`
  );
</script>

<button
  class={classes}
  disabled={disabled}
  aria-label={label}
  onclick={(e) => {
    if (!disabled && onClick) {
      e.preventDefault();
      onClick();
    }
  }}
>
  {#if icon}
    <span class="flex h-4 w-4">{@html icon}</span>
  {/if}
  {#if label && !icon}
    <span>{label}</span>
  {/if}
</button>

<style>
  button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
</style>
