<script lang="ts">
  interface Props {
    status?: 'idle' | 'active' | 'success' | 'warning' | 'error';
    label?: string;
    size?: 'sm' | 'md';
  }

  let {
    status = 'idle',
    label = '',
    size = 'md',
  }: Props = $props();

  const dotClasses = $derived(
    `h-3 w-3 rounded-full animate-pulse ${status === 'active' ? 'bg-nexus-success shadow-[0_0_8px_rgba(52,211,153,0.6)]' : status === 'success' ? 'bg-nexus-success' : status === 'warning' ? 'bg-nexus-warning' : status === 'error' ? 'bg-nexus-error' : 'bg-nexus-text-muted'}`
  );

  const sizeClass = $derived(size === 'sm' ? 'text-xs gap-1.5' : 'text-sm gap-2');
</script>

<div class={`flex items-center ${sizeClass}`}>
  <div class={dotClasses}></div>
  {#if label}
    <span class="text-nexus-text-secondary">{label}</span>
  {/if}
</div>
