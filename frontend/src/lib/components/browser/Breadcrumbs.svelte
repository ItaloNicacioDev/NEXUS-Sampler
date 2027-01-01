<script lang="ts">
  interface Props {
    provider: string;
  }

  let { provider }: Props = $props();

  function getProviderLabel(p: string): string {
    const labels: Record<string, string> = {
      samples: 'Samples',
      sfz: 'SFZ',
      kontakt: 'Kontakt',
      eastwest: 'EastWest',
      decent_sampler: 'Decent Sampler',
    };
    return labels[p] || p;
  }

  const crumbs = $derived([
    { label: 'NEXUS', value: 'root' },
    { label: 'Browser', value: 'browser' },
    { label: getProviderLabel(provider), value: provider },
  ]);
</script>

<nav class="flex items-center gap-2 text-xs text-nexus-text-muted">
  {#each crumbs as crumb, i}
    {#if i > 0}
      <svg class="h-3 w-3" fill="none" viewBox="0 0 24 24" stroke="currentColor">
        <path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M9 5l7 7-7 7" />
      </svg>
    {/if}
    <span class="flex items-center gap-1">
      {#if i < crumbs.length - 1}
        <span class="text-nexus-text">{crumb.label}</span>
      {:else}
        <span class="text-nexus-accent font-medium">{crumb.label}</span>
      {/if}
    </span>
  {/each}
</nav>
