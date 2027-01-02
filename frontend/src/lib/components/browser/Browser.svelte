<script lang="ts">
  import ProviderNav from './ProviderNav.svelte';
  import Breadcrumbs from './Breadcrumbs.svelte';
  import SamplesView from './SamplesView.svelte';
  import SFZView from './SFZView.svelte';
  import KontaktView from './KontaktView.svelte';
  import EastWestView from './EastWestView.svelte';
  import DecentSamplerView from './DecentSamplerView.svelte';
  import LibraryInstrumentsView from './LibraryInstrumentsView.svelte';
  import InstrumentCard from '../library/InstrumentCard.svelte';
  import {
    instrumentState,
    selectBrowserProvider,
    selectBrowserLibrary,
    isBrowserProvider,
    loadInstrument,
  } from '../../stores/instrumentStore.ts';
  import type { LibraryInfo, InstrumentInfo } from '../../services/libraryService';
  import { getLibraryService } from '../../stores/libraryStore.ts';
  import LoadingIndicator from '../design-system/LoadingIndicator.svelte';
  import Button from '../design-system/Button.svelte';
  import ErrorState from '../design-system/ErrorState.svelte';
  import SearchField from '../design-system/SearchField.svelte';

  let browserProvider = $derived(instrumentState.browserProvider);
  let browserSelectedLibrary = $derived(instrumentState.browserSelectedLibrary);
  let loading = $derived(instrumentState.browserLoading);
  let error = $derived(instrumentState.browserError);

  let searchQuery = $state('');
  let searchResults = $state<InstrumentInfo[]>([]);
  let searchLoading = $state(false);

  function selectProvider(provider: 'samples' | 'sfz' | 'kontakt' | 'eastwest' | 'decent_sampler') {
    selectBrowserProvider(provider);
    selectBrowserLibrary(null);
    searchQuery = '';
    searchResults = [];
  }

  function selectLibrary(lib: LibraryInfo) {
    selectBrowserLibrary(lib);
    searchQuery = '';
    searchResults = [];
  }

  async function handleSearch(value: string): Promise<void> {
    searchQuery = value;
    searchResults = [];
    if (!value) return;
    searchLoading = true;
    try {
      const results = await getLibraryService().searchInstruments(value);
      searchResults = results;
    } catch (e) {
      searchResults = [];
    } finally {
      searchLoading = false;
    }
  }

  function getProviderLabel(provider: string): string {
    const labels: Record<string, string> = {
      samples: 'Samples',
      sfz: 'SFZ',
      kontakt: 'Kontakt',
      eastwest: 'EastWest',
      decent_sampler: 'Decent Sampler',
    };
    return labels[provider] || provider;
  }

  function getProviderIcon(provider: string): string {
    const icons: Record<string, string> = {
      samples: '<path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.014m0 0l4.586-4.586a2 2 0 012.828 0L20 4m-2-2l1.586-1.586a2 2 0 012.828 0L24 8" />',
      sfz: '<path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M9 19v-6a2 2 0 00-2-2H5a2 2 0 00-2 2v6a2 2 0 002 2h2a2 2 0 002-2zm0 0V9a2 2 0 012-2h2a2 2 0 012 2v10m-6 0a2 2 0 002 2h2a2 2 0 002-2m0 0V5a2 2 0 012-2h2a2 2 0 012 2v6a2 2 0 002 2h2a2 2 0 002-2m0 0V5a2 2 0 012-2h2a2 2 0 012 2v12a2 2 0 01-2 2H7a2 2 0 01-2-2z" />',
      kontakt: '<path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M19 11H5m14 0a2 2 0 012 2v6a2 2 0 01-2 2H5a2 2 0 01-2-2v-6a2 2 0 012-2m14 0V9a2 2 0 00-2-2M5 11V9a2 2 0 00-2-2m0 0V5a2 2 0 012-2h12a2 2 0 012 2v4a2 2 0 01-2 2" />',
      eastwest: '<path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M4 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2V6zM14 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2V6zM4 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2v-2zM14 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2v-2zM4 10a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2v-2zM14 10a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2v-2z" />',
      decent_sampler: '<path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.014m0 0l4.586-4.586a2 2 0 012.828 0L20 4m-2-2l1.586-1.586a2 2 0 012.828 0L24 8" />',
    };
    return icons[provider] || icons.samples;
  }

  async function handleInstrumentLoad(path: string) {
    await loadInstrument(path);
  }

  function getProviderFormats(provider: string): string {
    const formats: Record<string, string> = {
      samples: 'WAV, AIFF, FLAC, OPUS',
      sfz: 'SFZ',
      kontakt: 'NKI, NKM, NCW, NICNT',
      eastwest: 'EWI',
      decent_sampler: 'DSPRESET, DSLIBRARY',
    };
    return formats[provider] || '';
  }
</script>

<div class="browser h-full flex flex-col overflow-hidden bg-nexus-bg">
  <!-- Header -->
  <div class="flex items-center justify-between px-6 py-4 border-b border-nexus-border bg-nexus-surface shrink-0 z-20">
    <div class="flex items-center gap-4">
      <div class="h-6 w-6 rounded bg-nexus-accent flex items-center justify-center text-nexus-bg text-xs font-bold">
        N
      </div>
      <div>
        {#if browserSelectedLibrary}
          <div class="flex items-center gap-4 cursor-pointer" onclick={() => selectBrowserLibrary(null)} role="button" tabindex="0">
            <svg class="h-5 w-5 text-nexus-text-secondary hover:text-nexus-text transition-colors" fill="none" viewBox="0 0 24 24" stroke="currentColor">
              <path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M15 19l-7-7 7-7" />
            </svg>
            <span class="text-sm font-medium text-nexus-text-secondary hover:text-nexus-text transition-colors">Voltar aos provedores</span>
          </div>
        {:else}
          <h1 class="text-lg font-bold text-nexus-text">{getProviderLabel(browserProvider ?? 'samples')}</h1>
          <p class="text-xs text-nexus-text-muted">Explorar instrumentos por formato</p>
        {/if}
      </div>

      <div class="flex items-center gap-3">
        <SearchField
          placeholder="Buscar instrumentos…"
          value={searchQuery}
          onInput={handleSearch}
        />
        {#if loading}
          <LoadingIndicator size="sm" message="Carregando…" />
        {/if}

        {#if error}
          <Button variant="danger" size="sm" onclick={() => {}}>
            <svg class="h-4 w-4 mr-1" fill="none" viewBox="0 0 24 24" stroke="currentColor">
              <path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M6 18L18 6M6 6l12 12" />
            </svg>
            Erro
          </Button>
        {/if}
      </div>
    </div>

    <!-- Breadcrumbs -->
    <div class="px-6 py-2 border-b border-nexus-border bg-nexus-surface shrink-0 z-10">
      <Breadcrumbs provider={browserProvider ?? 'samples'} library={browserSelectedLibrary} />
    </div>

    <!-- Main content: Provider sidebar + Content area -->
    <div class="flex-1 flex overflow-hidden">
      <!-- Provider Sidebar -->
      <aside class="w-64 border-r border-nexus-border bg-nexus-surface shrink-0 flex flex-col">
        <div class="p-4 border-b border-nexus-border">
          <h2 class="text-xs font-bold text-nexus-text-secondary uppercase tracking-tighter mb-3">Provedores</h2>
          <ProviderNav
            providers={[
              { value: 'samples', label: 'Samples', icon: getProviderIcon('samples'), formats: ['WAV', 'AIFF', 'FLAC', 'OPUS'] },
              { value: 'sfz', label: 'SFZ', icon: getProviderIcon('sfz'), formats: ['SFZ'] },
              { value: 'kontakt', label: 'Kontakt', icon: getProviderIcon('kontakt'), formats: ['NKI', 'NKM', 'NCW', 'NICNT'] },
              { value: 'eastwest', label: 'EastWest', icon: getProviderIcon('eastwest'), formats: ['EWI'] },
              { value: 'decent_sampler', label: 'Decent Sampler', icon: getProviderIcon('decent_sampler'), formats: ['DSPRESET', 'DSLIBRARY'] },
            ]}
            selected={browserProvider ?? 'samples'}
            onSelect={selectProvider}
          />
        </div>

        <!-- Provider info -->
        <div class="p-4 flex-1 overflow-y-auto nexus-scrollbar">
          <div class="space-y-3">
            <div class="flex items-start gap-3">
              <div class="h-8 w-8 rounded bg-nexus-surface-hover flex items-center justify-center text-nexus-accent">
                {#each getProviderIcon(browserProvider ?? 'samples').match(/<path[^>]*\/>/g) as path}
                  {@html path}
                {/each}
              </div>
              <div>
                <h3 class="text-sm font-semibold text-nexus-text">{getProviderLabel(browserProvider ?? 'samples')}</h3>
                <p class="text-xs text-nexus-text-secondary mt-1">{getProviderFormats(browserProvider ?? 'samples')}</p>
              </div>
            </div>
          </div>
        </div>
      </aside>

      <!-- Content Area -->
      <div class="flex-1 overflow-y-auto nexus-scrollbar p-6 bg-nexus-bg">
        {#if searchQuery}
          <div class="flex flex-col gap-3">
            <div class="flex justify-between items-center mb-2">
              <h2 class="text-lg font-semibold text-nexus-text">Resultados da busca</h2>
              <span class="text-xs text-nexus-text-muted">{searchResults.length} encontrado(s)</span>
            </div>
            {#if searchLoading}
              <div class="flex flex-col items-center justify-center h-64">
                <LoadingIndicator size="lg" message="Buscando instrumentos…" />
              </div>
            {:else if searchResults.length === 0}
              <div class="flex flex-col items-center justify-center h-64 text-nexus-text-muted">
                <p>Nenhum instrumento encontrado para “{searchQuery}”.</p>
              </div>
            {:else}
              <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-4" role="grid" aria-label="Resultados da busca">
                {#each searchResults as inst}
                  <div role="gridcell">
                    <InstrumentCard {inst} onDblclick={() => handleInstrumentLoad(inst.filePath)} />
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        {:else if browserSelectedLibrary}
          <LibraryInstrumentsView
            library={browserSelectedLibrary}
            onBack={() => selectBrowserLibrary(null)}
            onInstrumentLoad={handleInstrumentLoad}
          />
        {:else if loading}
          <div class="flex flex-col items-center justify-center h-64">
            <LoadingIndicator size="lg" message="Carregando instrumentos…" />
          </div>
        {:else if error}
          <ErrorState
            title="Erro ao carregar instrumentos"
            description={error}
            onclick={() => {}}
          />
        {:else if browserProvider === 'samples'}
          <SamplesView />
        {:else if browserProvider === 'sfz'}
          <SFZView />
        {:else if browserProvider === 'kontakt'}
          <KontaktView />
        {:else if browserProvider === 'eastwest'}
          <EastWestView />
        {:else if browserProvider === 'decent_sampler'}
          <DecentSamplerView />
        {:else}
          <SamplesView />
        {/if}
      </div>
    </div>
  </div>
</div>

<style>
  .browser {
    height: 100%;
  }
</style>
