<script lang="ts">
  import { onMount } from 'svelte';
  import Header from './lib/components/layout/Header.svelte';
  import Sidebar from './lib/components/layout/Sidebar.svelte';
  import ContentArea from './lib/components/layout/ContentArea.svelte';
  import LibraryBrowser from './lib/components/library/LibraryBrowser.svelte';
  import {
    initLibraryService,
    loadLibraries,
    loadInstrumentDetail,
    libraryState,
  } from './lib/stores/libraryStore.ts';
  import { createMemoryLibraryService } from './lib/services/memoryAdapter.ts';

  let active = 'play';

  function onNavigate(section: string) {
    active = section;
  }

  async function handleLibraryDblclick(libraryId: string) {
    // Duplo clique em biblioteca → abrir detalhe via store
    await loadLibraryDetail(libraryId);
  }

  async function handleInstrumentLoad(instrumentId: string) {
    // Duplo clique em instrumento → carregar no Play
    await loadInstrumentDetail(instrumentId);
    active = 'play';
  }

  async function handleAddLibrary() {
    // Abrir dialog de pasta via serviço (Tauri invoke / WebView2)
    console.log('Adicionar pasta de biblioteca');
  }

  onMount(() => {
    initLibraryService(createMemoryLibraryService());
    loadLibraries();
  });
</script>

<main class="nexus-app h-screen w-screen flex flex-col overflow-hidden">
  <Header active={active} onNavigate={onNavigate} />
  <div class="flex-1 flex overflow-hidden">
    <Sidebar active={active} onNavigate={onNavigate} />
    {#if active === 'library'}
      <LibraryBrowser
        onLibraryDblclick={handleLibraryDblclick}
        onAddLibrary={handleAddLibrary}
        onInstrumentLoad={handleInstrumentLoad}
      />
    {:else}
      <ContentArea active={active} />
    {/if}
  </div>
</main>

<style lang="postcss">
  @tailwind base;
  @tailwind components;
  @tailwind utilities;

  @layer base {
    .nexus-app {
      @apply bg-nexus-bg text-nexus-text;
      font-family: 'Inter', system-ui, -apple-system, sans-serif;
      -webkit-font-smoothing: antialiased;
    }
  }
</style>
