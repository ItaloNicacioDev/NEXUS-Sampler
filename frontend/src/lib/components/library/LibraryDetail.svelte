<script lang="ts">
  import InstrumentCard from './InstrumentCard.svelte';
  import StatusIndicator from '../design-system/StatusIndicator.svelte';
  import Button from '../design-system/Button.svelte';
  import LoadingIndicator from '../design-system/LoadingIndicator.svelte';
  import EmptyState from '../design-system/EmptyState.svelte';
  import ErrorState from '../design-system/ErrorState.svelte';
  import { refreshCovers, removeLibrary } from '../../stores/libraryStore.ts';

  interface Props {
    library: import('../../services/libraryService.ts').LibraryInfo;
    instruments: import('../../services/libraryService.ts').InstrumentInfo[];
    onInstrumentLoad: (id: string) => void;
    onBack: () => void;
    loading: boolean;
    error: string | null;
  }

  let {
    library,
    instruments,
    onInstrumentLoad,
    onBack,
    loading,
    error,
  }: Props = $props();

  function handleInstrumentDblclick(instId: string) {
    onInstrumentLoad(instId);
  }

  async function handleRemoveLibrary(id: string): Promise<void> {
    await removeLibrary(id);
    onBack();
  }

  let emptyIcon = $derived(`<svg class="mx-auto h-12 w-12 opacity-30" fill="none" viewBox="0 0 24 24" stroke="currentColor"><path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z" /></svg>`);
</script>

<div class="library-detail h-full flex flex-col overflow-hidden bg-nexus-bg">
  <!-- Header da biblioteca selecionada -->
  <div class="flex items-center justify-between px-6 py-4 border-b border-nexus-border bg-nexus-surface shrink-0 z-10">
    <div class="flex items-center gap-4 cursor-pointer" onclick={onBack} role="button" tabindex="0">
      <svg class="h-5 w-5 text-nexus-text-secondary hover:text-nexus-text transition-colors" fill="none" viewBox="0 0 24 24" stroke="currentColor">
        <path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M15 19l-7-7 7-7" />
      </svg>
      <span class="text-sm font-medium text-nexus-text-secondary hover:text-nexus-text transition-colors">Voltar às bibliotecas</span>
    </div>

    <div class="flex items-center gap-3">
      <Button variant="secondary" size="sm" onclick={refreshCovers}>
        Atualizar capas
      </Button>
      <Button variant="danger" size="sm" onclick={() => handleRemoveLibrary(library.id)}>
        Remover biblioteca
      </Button>
    </div>
  </div>

  <!-- Capa + informações da biblioteca -->
  <div class="px-6 py-4 bg-nexus-surface border-b border-nexus-border shrink-0 z-10">
    <div class="flex flex-col lg:flex-row gap-6">
      <div class="library-detail-cover relative aspect-[4/3] w-64 lg:w-auto shrink-0 overflow-hidden rounded-lg border border-nexus-border bg-nexus-surface-hover">
        {#if library.coverUrl}
          <img class="cover-img w-full h-full object-cover" src={library.coverUrl} alt={`Capa de ${library.name}`} />
        {:else}
          <div class="cover-placeholder w-full h-full flex flex-col items-center justify-center text-nexus-text-muted">
            <div class="w-24 h-24 rounded bg-nexus-border flex items-center justify-center text-nexus-text-secondary text-4xl font-bold mb-2">
              {library.name.charAt(0).toUpperCase()}
            </div>
            <span class="text-sm uppercase tracking-wider">Sem capa</span>
          </div>
        {/if}
        {#if library.status === 'indexing'}
          <div class="absolute top-2 right-2">
            <StatusIndicator status="active" size="sm" />
          </div>
        {:else if library.status === 'error'}
          <div class="absolute top-2 right-2">
            <StatusIndicator status="error" size="sm" />
          </div>
        {/if}
      </div>

      <div class="flex-1">
        <h1 class="text-2xl font-bold text-nexus-text mb-1">{library.name}</h1>
        <p class="text-nexus-text-secondary text-sm mb-3">
          {library.creator} · {library.format}
        </p>
        <div class="flex gap-4">
          <div class="flex flex-col">
            <span class="text-xs text-nexus-text-muted uppercase tracking-tighter">Instrumentos</span>
            <span class="text-lg font-semibold text-nexus-text">{instruments.length}</span>
          </div>
          <div class="flex flex-col">
            <span class="text-xs text-nexus-text-muted uppercase tracking-tighter">Status</span>
            <span class="text-sm font-medium flex items-center gap-1">
              <StatusIndicator status={library.status === 'error' ? 'error' : library.status === 'indexing' ? 'active' : 'success'} size="sm" />
              <span class="text-xs capitalize">{library.status}</span>
            </span>
          </div>
        </div>
      </div>
    </div>
  </div>

  <!-- Lista de instrumentos -->
  <div class="flex-1 overflow-y-auto nexus-scrollbar p-6">
    {#if loading}
      <div class="flex flex-col items-center justify-center h-64">
        <LoadingIndicator message="Carregando instrumentos…" size="lg" />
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
          class="instrument-list grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-4"
          role="grid"
          aria-label="Instrumentos da biblioteca"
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

<style>
  .library-detail {
    height: 100%;
  }

  .cover-img {
    display: block;
  }
</style>
