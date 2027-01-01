<script lang="ts">
  import { onMount } from 'svelte';
  import Header from './lib/components/layout/Header.svelte';
  import Sidebar from './lib/components/layout/Sidebar.svelte';
  import ContentArea from './lib/components/layout/ContentArea.svelte';
  import LibraryBrowser from './lib/components/library/LibraryBrowser.svelte';
  import LibraryDetail from './lib/components/library/LibraryDetail.svelte';
  import Browser from './lib/components/browser/Browser.svelte';
  import {
    initLibraryService,
    loadLibraries,
    loadInstrument,
    libraryState,
  } from './lib/stores/libraryStore.ts';
  import { createTauriLibraryService } from './lib/services/tauriAdapter.ts';
  import { createWebView2LibraryService } from './lib/services/webView2Adapter.ts';

  let active = 'play';

  function onNavigate(section: string) {
    active = section;
  }

  async function handleLibraryDblclick(libraryId: string) {
    // Duplo clique em biblioteca → abrir detalhe
    const lib = libraryState.libraries.find((l) => l.id === libraryId);
    if (lib) {
      libraryState.selectedLibrary = lib;
    }
    await loadLibraries();
  }

  async function handleInstrumentLoad(instrumentId: string) {
    // Duplo clique em instrumento → carregar pela engine real
    await loadInstrument(instrumentId);
    active = 'play';
  }

  async function handleAddLibrary() {
    // Abrir dialog de pasta via serviço (Tauri invoke / WebView2)
    console.log('Adicionar pasta de biblioteca');
  }

  // Detecta o ambiente: WebView2 (VST3) ou Tauri (Standalone)
  function isWebView2Environment(): boolean {
    return typeof window !== 'undefined' && !!window.chrome?.webview;
  }

  function isTauriEnvironment(): boolean {
    return typeof window !== 'undefined' && !!(window as any).__TAURI__;
  }

  onMount(async () => {
    let svc: import('./lib/services/libraryService.ts').LibraryService;

    if (isWebView2Environment()) {
      svc = createWebView2LibraryService();
      console.log('Ambiente VST3 WebView2 detectado');
    } else if (isTauriEnvironment()) {
      svc = createTauriLibraryService();
      console.log('Ambiente Standalone Tauri detectado');
    } else {
      // Ambiente de desenvolvimento (navegador sem adaptador real)
      // Não usar memoryAdapter em produção. Apresentar erro explícito.
      console.error(
        'Nenhum adaptador real disponível (Tauri ou WebView2). ' +
        'O frontend requer Standalone (Tauri) ou VST3 (WebView2) para funcionar.'
      );
      return;
    }

    initLibraryService(svc);
    await loadLibraries();
  });
</script>

<main class="nexus-app h-screen w-screen flex flex-col overflow-hidden">
  <Header active={active} onNavigate={onNavigate} />
  <div class="flex-1 flex overflow-hidden">
    <Sidebar active={active} onNavigate={onNavigate} />
    {#if active === 'library'}
      {#if libraryState.selectedLibrary}
        <LibraryDetail
          library={libraryState.selectedLibrary}
          instruments={[]}
          onInstrumentLoad={handleInstrumentLoad}
          onBack={() => { libraryState.selectedLibrary = null; }}
          loading={libraryState.loadState.status === 'loading'}
          error={libraryState.loadState.error}
        />
      {:else}
        <LibraryBrowser
          onLibraryDblclick={handleLibraryDblclick}
          onAddLibrary={handleAddLibrary}
          onInstrumentLoad={handleInstrumentLoad}
        />
      {/if}
    {:else if active === 'browser'}
      <Browser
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
