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
      l.format.toLowerCase().includes('ewi')
    )
  );
  let loading = $derived(instrumentState.libraryLoading);

  async function handleLibraryDblclick(lib: import('../../services/libraryService').LibraryInfo) {
    if (onLibrarySelect) {
      onLibrarySelect(lib);
    }
  }

  let emptyIcon = $derived(`<svg class="mx-auto h-12 w-12 opacity-30" fill="none" viewBox="0 0 24 24" stroke="currentColor"><path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M4 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2V6zM14 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2V6zM4 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2v-2zM14 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2v-2zM4 10a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2v-2zM14 10a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2v-2z" /></svg>`);
</script>

<div class="provider-view h-full flex flex-col overflow-hidden bg-nexus-bg">
  <div class="flex-1 overflow-y-auto nexus-scrollbar p-6">
    {#if loading}
      <div class="flex flex-col items-center justify-center h-64">
        <LoadingIndicator size="lg" message="Carregando bibliotecas EastWest…" />
      </div>
    {:else if libraries.length === 0}
      <EmptyState
        title="Nenhuma biblioteca EastWest encontrada"
        description="Não foram encontrados arquivos EWI nas bibliotecas indexadas. O suporte atual é limitado ao formato EWI."
        icon={emptyIcon}
      />
    {:else}
      <div class="flex flex-col gap-4">
        <div class="flex justify-between items-center mb-3">
          <h2 class="text-lg font-semibold text-nexus-text">Bibliotecas EastWest</h2>
          <span class="text-xs text-nexus-text-muted">{libraries.length} biblioteca(s)</span>
        </div>
        <div
          class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-4"
          role="grid"
          aria-label="Bibliotecas EastWest"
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
