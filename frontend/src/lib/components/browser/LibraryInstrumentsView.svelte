<script lang="ts">
  import InstrumentCard from '../library/InstrumentCard.svelte';
  import { libraryState, loadLibraryDetail } from '../../stores/libraryStore.ts';
  import { instrumentState, selectBrowserLibrary, loadInstrument, loadLibraries } from '../../stores/instrumentStore.ts';
  import { EmptyState } from '../design-system/EmptyState.svelte';
  import { LoadingIndicator } from '../design-system/LoadingIndicator.svelte';
  import { ErrorState } from '../design-system/ErrorState.svelte';

  interface Props {
    library: import('../../services/libraryService').LibraryInfo;
    onBack: () => void;
    onInstrumentLoad: (id: string) => void;
  }

  let { library, onBack, onInstrumentLoad }: Props = $props();

  let instruments = $derived(libraryState.instruments);
  let loading = $derived(instrumentState.browserLoading || libraryState.loading);
  let error = $derived(instrumentState.browserError || libraryState.error);

  let emptyIcon = $derived(`<svg class="mx-auto h-12 w-12 opacity-30" fill="none" viewBox="0 0 24 24" stroke="currentColor"><path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z" /></svg>`);

  async function handleInstrumentDblclick(instId: string) {
    await onInstrumentLoad(instId);
  }

  async function loadInstrumentsForLibrary() {
    const svc = instrumentState.libraries.length > 0
      ? (globalThis as any).__nexusLibraryService
      : null;
    // Use libraryStore's loadLibraryDetail which calls svc.listInstruments
    await loadLibraryDetail(library.id);
  }
</script>

<div class="library-instruments-view h-full flex flex-col overflow-hidden bg-nexus-bg">
  <!-- Header -->
  <div class="flex items-center justify-between px-6 py-4 border-b border-nexus-border bg-nexus-surface shrink-0 z-10">
    <div class="flex items-center gap-4 cursor-pointer" onclick={onBack} role="button" tabindex="0">
      <svg class="h-5 w-5 text-nexus-text-secondary hover:text-nexus-text transition-colors" fill="none" viewBox="0 0 24 24" stroke="currentColor">
        <path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M15 19l-7-7 7-7" />
      </svg>
      <span class="text-sm font-medium text-nexus-text-secondary hover:text-nexus-text transition-colors">Voltar aos provedores</span>
    </div>

    <div class="flex items-center gap-3">
      <h1 class="text-lg font-bold text-nexus-text">{library.name}</h1>
      <span class="text-xs text-nexus-text-muted">{library.format} · {library.instrumentCount} instrumento(s)</span>
    </div>
  </div>

  <!-- Content -->
  <div class="flex-1 overflow-y-auto nexus-scrollbar p-6">
    {#if loading}
      <div class="flex flex-col items-center justify-center h-64">
        <LoadingIndicator size="lg" message="Carregando instrumentos…" />
      </div>
    {:else if error}
      <ErrorState title="Erro" description={error} onclick={() => {}} />
    {:else if instruments.length === 0}
      <EmptyState
        title="Nenhum instrumento nesta biblioteca"
        description="Esta biblioteca não contém instrumentos compatíveis ou ainda não foi indexada."
        icon={emptyIcon}
      />
    {:else}
      <div class="flex flex-col gap-3">
        <div class="flex justify-between items-center mb-3">
          <h2 class="text-lg font-semibold text-nexus-text">Instrumentos</h2>
          <span class="text-xs text-nexus-text-muted">{instruments.length} encontrado(s)</span>
        </div>
        <div
          class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-4"
          role="grid"
          aria-label="Instrumentos"
        >
          {#each instruments as inst}
            <div role="gridcell">
              <InstrumentCard {inst} onDblclick={handleInstrumentDblclick} />
            </div>
          {/each}
        </div>
      </div>
    {/if}
  </div>
</div>

<script>
  import { loadLibraryDetail } from '../../stores/libraryStore.ts';
</script>

<style>
  .library-instruments-view {
    height: 100%;
  }
</style>
