<script lang="ts">
  import LibraryGrid from './LibraryGrid.svelte';
  import SearchField from '../design-system/SearchField.svelte';
  import Dropdown from '../design-system/Dropdown.svelte';
  import Button from '../design-system/Button.svelte';
  import LoadingIndicator from '../design-system/LoadingIndicator.svelte';
  import EmptyState from '../design-system/EmptyState.svelte';
  import ErrorState from '../design-system/ErrorState.svelte';

  interface Props {
    onLibraryDblclick?: (id: string) => void;
    onAddLibrary?: () => void;
  }

  let { onLibraryDblclick, onAddLibrary }: Props = $props();

  let libraries = $derived(libraryState.filteredLibraries);
  let loading = $derived(libraryState.loading);
  let error = $derived(libraryState.error);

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

  let emptyIcon = $derived(`<svg class="mx-auto h-12 w-12 opacity-30" fill="none" viewBox="0 0 24 24" stroke="currentColor"><path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M4 7v10c0 2.21 3.582 4 8 4s8-1.79 8-4V7M4 7c0 2.21 3.582 4 8 4s8-1.79 8-4M4 7c0-2.21 3.582-4 8-4s8 1.79 8 4m0 5c0 2.21-3.582 4-8 4s-8-1.79-8-4" /></svg>`);
</script>

<div class="library-browser h-full flex flex-col overflow-hidden bg-nexus-bg">
  <!-- Header da seção -->
  <div class="flex items-center justify-between px-6 py-4 border-b border-nexus-border bg-nexus-surface shrink-0 z-10">
    <div>
      <h1 class="text-xl font-bold text-nexus-text">Biblioteca</h1>
      <p class="text-xs text-nexus-text-muted">
        {libraries.length} {libraries.length === 1 ? 'biblioteca' : 'bibliotecas'}
      </p>
    </div>

    <div class="flex items-center gap-3">
      <Button variant="secondary" size="sm" onClick={refreshCovers}>
        <svg class="h-4 w-4 mr-1" fill="none" viewBox="0 0 24 24" stroke="currentColor">
          <path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15" />
        </svg>
        Atualizar capas
      </Button>
      <Button variant="primary" size="sm" onClick={onAddLibrary}>
        <svg class="h-4 w-4 mr-1" fill="none" viewBox="0 0 24 24" stroke="currentColor">
          <path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M12 6v6m0 0v6m0-6h6m-6 0H6" />
        </svg>
        Adicionar biblioteca
      </Button>
    </div>
  </div>

  <!-- Barra de pesquisa e filtros -->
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

  <!-- Conteúdo principal -->
  <div class="flex-1 overflow-y-auto nexus-scrollbar p-6">
    {#if loading}
      <div class="flex flex-col items-center justify-center h-64">
        <LoadingIndicator message="Carregando bibliotecas…" size="lg" />
      </div>
    {:else if error}
      <ErrorState title="Erro ao carregar biblioteca" description={error} onRetry={() => {}} />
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
