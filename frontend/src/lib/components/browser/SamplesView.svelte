<script lang="ts">
  import LibraryCard from '../library/LibraryCard.svelte';
  import { instrumentState } from '../../stores/instrumentStore.ts';
  import LoadingIndicator from '../design-system/LoadingIndicator.svelte';
  import EmptyState from '../design-system/EmptyState.svelte';

  interface Props {
    onLibrarySelect?: (lib: import('../../services/libraryService').LibraryInfo) => void;
  }

  let { onLibrarySelect }: Props = $props();

  let libraries = $derived(
    instrumentState.libraries.filter((l) =>
      ['wav', 'aiff', 'flac', 'opus'].some((f) =>
        l.format.toLowerCase().includes(f)
      )
    )
  );
  let loading = $derived(instrumentState.libraryLoading);

  async function handleLibraryDblclick(lib: import('../../services/libraryService').LibraryInfo) {
    if (onLibrarySelect) {
      onLibrarySelect(lib);
    }
  }

  let emptyIcon = $derived(`<svg class="mx-auto h-12 w-12 opacity-30" fill="none" viewBox="0 0 24 24" stroke="currentColor"><path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M4 7v10c0 2.21 3.582 4 8 4s8-1.79 8-4V7M4 7c0 2.21 3.582 4 8 4s8-1.79 8-4M4 7c0-2.21 3.582-4 8-4s8 1.79 8-4m0 5c0 2.21-3.582 4-8 4s-8-1.79-8-4" /></svg>`);
</script>

<div class="provider-view h-full flex flex-col overflow-hidden bg-nexus-bg">
  <div class="flex-1 overflow-y-auto nexus-scrollbar p-6">
    {#if loading}
      <div class="flex flex-col items-center justify-center h-64">
        <LoadingIndicator size="lg" message="Carregando samples…" />
      </div>
    {:else if libraries.length === 0}
      <EmptyState
        title="Nenhum sample encontrado"
        description="Não foram encontrados samples WAV, AIFF, FLAC ou OPUS nas bibliotecas indexadas."
        icon={emptyIcon}
      />
    {:else}
      <div class="flex flex-col gap-4">
        <div class="flex justify-between items-center mb-3">
          <h2 class="text-lg font-semibold text-nexus-text">Samples de Áudio</h2>
          <span class="text-xs text-nexus-text-muted">{libraries.length} biblioteca(s)</span>
        </div>
        <div
          class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-4"
          role="grid"
          aria-label="Samples de áudio"
        >
          {#each libraries as lib}
            <div role="gridcell">
              <LibraryCard {lib} onDblclick={() => handleLibraryDblclick(lib)} />
            </div>
          {/each}
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .provider-view {
    height: 100%;
  }
</style>
