<script lang="ts">
  import LibraryGrid from './LibraryGrid.svelte';
  import LibraryDetail from './LibraryDetail.svelte';
  import SearchField from '../design-system/SearchField.svelte';
  import Dropdown from '../design-system/Dropdown.svelte';
  import Button from '../design-system/Button.svelte';
  import LoadingIndicator from '../design-system/LoadingIndicator.svelte';
  import EmptyState from '../design-system/EmptyState.svelte';
  import ErrorState from '../design-system/ErrorState.svelte';
  import { libraryState, setFilters, getFilteredLibraries, getLibraryService, refreshCovers, removeLibrary } from '../../stores/libraryStore.ts';
  import type { LibraryInfo, InstrumentInfo } from '../../services/libraryService.ts';

  interface Props {
    onLibraryDblclick?: (id: string) => void;
    onAddLibrary?: () => void;
    onInstrumentLoad?: (id: string) => void;
  }

  let { onLibraryDblclick, onAddLibrary, onInstrumentLoad }: Props = $props();

  let libraries = $derived(getFilteredLibraries());
  let loading = $derived(libraryState.libraryLoading);
  let error = $derived(libraryState.libraryError);
  let selectedLibrary = $derived(libraryState.selectedLibrary);

  // Instrumentos da biblioteca selecionada (carregados via serviço)
  let localInstruments = $state<InstrumentInfo[]>([]);
  let localLoading = $state(false);
  let localError = $state<string | null>(null);

  $effect(() => {
    if (!selectedLibrary) {
      localInstruments = [];
      return;
    }
    localLoading = true;
    localError = null;
    getLibraryService().listInstruments(selectedLibrary.id)
      .then((insts) => { localInstruments = insts; })
      .catch((e) => { localError = e instanceof Error ? e.message : 'Falha ao carregar instrumentos'; })
      .finally(() => { localLoading = false; });
  });

  let formatOptions = $derived(
    ['Todos', ...Array.from(new Set(libraries.map(l => l.format).filter(Boolean)))].map(f => ({
      value: f,
      label: f,
    }))
  );

  function handleSearch(value: string) {
    setFilters({ search: value });
  }

  function handleFormatChange(value: string) {
    setFilters({ format: value === 'Todos' ? null : value });
  }

  function handleSortChange(value: string) {
    setFilters({ sort: value as any, sortDir: 'asc' });
  }

  async function handleRemoveLibrary(id: string): Promise<void> {
    await removeLibrary(id);
    libraryState.selectedLibrary = null;
  }

  let emptyIcon = $derived(`<svg class="mx-auto h-12 w-12 opacity-30" fill="none" viewBox="0 0 24 24" stroke="currentColor"><path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M4 7v10c0 2.21 3.582 4 8 4s8-1.79 8-4V7M4 7c0 2.21 3.582 4 8 4s8-1.79 8-4M4 7c0-2.21 3.582-4 8-4s8 1.79 8 4m0 5c0 2.21-3.582 4-8 4s-8-1.79-8-4" /></svg>`);
</script>

<div class="library-browser h-full flex flex-col overflow-hidden bg-nexus-bg">
  <!-- Header da seção -->
  <div class="flex items-center justify-between px-6 py-4 border-b border-nexus-border bg-nexus-surface shrink-0 z-10">
    <div>
      {#if selectedLibrary}
        <div class="flex items-center gap-4 cursor-pointer" onclick={() => libraryState.selectedLibrary = null} role="button" tabindex="0">
          <svg class="h-5 w-5 text-nexus-text-secondary hover:text-nexus-text transition-colors" fill="none" viewBox="0 0 24 24" stroke="currentColor">
            <path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M15 19l-7-7 7-7" />
          </svg>
          <span class="text-sm font-medium text-nexus-text-secondary hover:text-nexus-text transition-colors">Voltar às bibliotecas</span>
        </div>
      {:else}
        <h1 class="text-xl font-bold text-nexus-text">Biblioteca</h1>
        <p class="text-xs text-nexus-text-muted">
          {libraries.length} {libraries.length === 1 ? 'biblioteca' : 'bibliotecas'}
        </p>
      {/if}
    </div>

    <div class="flex items-center gap-3">
      {#if selectedLibrary}
        <Button variant="secondary" size="sm" onclick={refreshCovers}>
          Atualizar capas
        </Button>
        <Button variant="danger" size="sm" onclick={() => handleRemoveLibrary(selectedLibrary.id)}>
          Remover biblioteca
        </Button>
      {:else}
        <Button variant="secondary" size="sm" onclick={refreshCovers}>
          Atualizar capas
        </Button>
        <Button variant="primary" size="sm" onclick={onAddLibrary}>
          <svg class="h-4 w-4 mr-1" fill="none" viewBox="0 0 24 24" stroke="currentColor">
            <path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M12 6v6m0 0v6m0-6h6m-6 0H6" />
          </svg>
          Adicionar biblioteca
        </Button>
      {/if}
    </div>
  </div>

  <!-- Barra de pesquisa e filtros (apenas na visão de bibliotecas) -->
  {#if !selectedLibrary}
    <div class="px-6 py-3 bg-nexus-surface border-b border-nexus-border shrink-0 z-10">
      <div class="grid grid-cols-1 md:grid-cols-12 gap-4">
        <div class="md:col-span-6 lg:col-span-8">
          <SearchField
            placeholder="Buscar bibliotecas…"
            value={libraryState.filters.search}
            onInput={handleSearch}
          />
        </div>
        <div class="md:col-span-3 lg:col-span-2">
          <Dropdown
            label="Formato"
            options={formatOptions}
            value={libraryState.filters.format ?? 'Todos'}
            onChange={handleFormatChange}
          />
        </div>
        <div class="md:col-span-3 lg:col-span-2">
          <Dropdown
            label="Ordenar"
            options={[
              { value: 'name', label: 'Nome' },
              { value: 'format', label: 'Formato' },
              { value: 'count', label: 'Qtde.' },
            ]}
            value={libraryState.filters.sort}
            onChange={handleSortChange}
          />
        </div>
      </div>
    </div>
  {/if}

  <!-- Conteúdo principal -->
  <div class="flex-1 overflow-y-auto nexus-scrollbar p-6">
    {#if selectedLibrary}
      <LibraryDetail
        library={selectedLibrary}
        instruments={localInstruments}
        onInstrumentLoad={onInstrumentLoad}
        onBack={() => { libraryState.selectedLibrary = null; }}
        loading={localLoading}
        error={localError}
      />
    {:else if localLoading}
      <div class="flex flex-col items-center justify-center h-64">
        <LoadingIndicator message="Carregando bibliotecas…" size="lg" />
      </div>
    {:else if localError}
      <ErrorState title="Erro ao carregar biblioteca" description={localError} onclick={() => {}} />
    {:else if libraries.length === 0}
      <EmptyState
        title="Nenhuma biblioteca cadastrada"
        description="Adicione uma pasta de samples para começar a indexar suas bibliotecas."
        icon={emptyIcon}
      />
    {:else}
      <LibraryGrid
        {libraries}
        onLibraryDblclick={onLibraryDblclick}
      />
    {/if}
  </div>
</div>

<style>
  .library-browser {
    height: 100%;
  }
</style>
