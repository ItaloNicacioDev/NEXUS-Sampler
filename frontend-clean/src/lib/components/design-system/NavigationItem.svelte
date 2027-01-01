<script lang="ts">
  interface Props {
    selected?: boolean;
    label?: string;
    icon?: string;
    onClick?: () => void;
    disabled?: boolean;
  }

  let {
    selected = false,
    label = '',
    icon,
    onClick,
    disabled = false,
  }: Props = $props();

  const classes = $derived(
    `flex items-center gap-2 px-3 py-2 rounded-md text-sm transition-all duration-150 ${selected ? 'bg-nexus-surface-active text-nexus-accent border-l-2 border-l-nexus-accent' : 'text-nexus-text-secondary hover:bg-nexus-surface-hover hover:text-nexus-text border-transparent'} ${disabled ? 'opacity-50 cursor-not-allowed' : 'cursor-pointer'}`
  );
</script>

<div
  role="button"
  tabindex={disabled ? undefined : 0}
  aria-pressed={selected || undefined}
  aria-disabled={disabled || undefined}
  class={classes}
  onclick={(e) => {
    if (!disabled && onClick) {
      e.preventDefault();
      onClick();
    }
  }}
>
  {#if icon}
    <span class="h-4 w-4 shrink-0">{@html icon}</span>
  {/if}
  {#if label}
    <span class="truncate">{label}</span>
  {/if}
</div>
