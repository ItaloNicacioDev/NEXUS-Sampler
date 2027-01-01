<script lang="ts">
  import { StatusIndicator } from '../design-system/StatusIndicator.svelte';

  interface Props {
    instrument: import('../../services/libraryService').InstrumentInfo;
    onDblclick?: (id: string) => void;
  }

  let { instrument, onDblclick }: Props = $props();

  function handleDblclick() {
    if (onDblclick) {
      onDblclick(instrument.id);
    }
  }

  function getFormatColor(format: string): string {
    const map: Record<string, string> = {
      nki: 'text-nexus-accent',
      nkm: 'text-nexus-accent',
      sfz: 'text-nexus-success',
      dspreset: 'text-nexus-warning',
      dslibrary: 'text-nexus-warning',
      wav: 'text-nexus-info',
      aiff: 'text-nexus-info',
      flac: 'text-nexus-info',
      opus: 'text-nexus-info',
      ewi: 'text-nexus-error',
    };
    return map[format.toLowerCase()] || 'text-nexus-text-secondary';
  }
</script>

<div
  class="instrument-card group flex flex-col p-3 rounded-lg border border-nexus-border bg-nexus-surface transition-all duration-200 hover:border-nexus-accent hover:shadow-sm cursor-pointer"
  ondblclick={handleDblclick}
  role="button"
  tabindex="0"
  aria-label={`Carregar instrumento ${instrument.name}`}
  onkeydown={(e: KeyboardEvent) => {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      handleDblclick();
    }
  }}
>
  <div class="flex items-center justify-between mb-2">
    <h3 class="instrument-name font-semibold text-nexus-text truncate" title={instrument.name}>
      {instrument.name}
    </h3>
    <span class="instrument-format text-[10px] font-medium {getFormatColor(instrument.format)} uppercase tracking-tighter">
      {instrument.format}
    </span>
  </div>

  <div class="flex items-center justify-between text-xs text-nexus-text-secondary mb-1">
    <span class="instrument-library truncate" title={instrument.libraryName}>
      {instrument.libraryName}
    </span>
    <span class="instrument-id font-mono text-nexus-text-muted">
      {instrument.id.slice(0, 8)}
    </span>
  </div>

  {#if instrument.articulationNames.length > 0}
    <div class="flex gap-1 mt-auto">
      {#each instrument.articulationNames.slice(0, 4) as articulation}
        <span class="articulation-tag text-[10px] bg-nexus-surface-hover text-nexus-text-secondary px-1.5 py-0.5 rounded">
          {articulation}
        </span>
      {/each}
    </div>
  {/if}

  <div class="absolute inset-0 bg-nexus-accent/0 group-hover:bg-nexus-accent/5 transition-colors duration-200 pointer-events-none"></div>
</div>

<style>
  .instrument-card {
    display: block;
  }

  .instrument-card:focus-visible {
    outline: 2px solid var(--color-nexus-accent);
    outline-offset: 2px;
  }
</style>
