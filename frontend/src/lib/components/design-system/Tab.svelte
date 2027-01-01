<script lang="ts">
  interface Props {
    items: { label: string; value: string; onClick?: () => void }[];
    active?: string;
    orientation?: 'horizontal' | 'vertical';
  }

  let {
    items = [],
    active = '',
    orientation = 'horizontal',
  }: Props = $props();

  const dirClass = $derived(orientation === 'horizontal' ? 'flex' : 'flex-col');
</script>

<div class={dirClass} role="tablist">
  {#each items as item}
    <button
      role="tab"
      aria-selected={active === item.value}
      class={`flex items-center gap-2 px-3 py-1.5 rounded-md text-sm font-medium transition-all duration-150 ${
        active === item.value
          ? 'bg-nexus-accent text-nexus-bg border border-nexus-accent shadow-sm'
          : 'text-nexus-text-secondary hover:bg-nexus-surface-hover hover:text-nexus-text border-transparent'
      }`}
      onclick={() => item.onClick?.()}
    >
      {item.label}
    </button>
  {/each}
</div>
