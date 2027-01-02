<script lang="ts">
  import { onMount } from 'svelte';
  import Header from './lib/components/layout/Header.svelte';
  import Sidebar from './lib/components/layout/Sidebar.svelte';
  import InstrumentPlayer from './lib/components/play/InstrumentPlayer.svelte';
  import LibraryBrowser from './lib/components/library/LibraryBrowser.svelte';
  import Browser from './lib/components/browser/Browser.svelte';
  import Settings from './lib/components/settings/Settings.svelte';
  import MidiKeyboard from './lib/components/design-system/MidiKeyboard.svelte';
  import { initLibraryService, loadLibraries } from './lib/stores/libraryStore.ts';
  import { createTauriLibraryService } from './lib/services/tauriAdapter.ts';
  import { createWebView2LibraryService } from './lib/services/webView2Adapter.ts';

  let active = $state('play');

  function onNavigate(section: string) {
    active = section;
  }

  async function handleInstrumentLoad(pathOrId: string) {
    // Duplo clique em instrumento → carregamento real pela engine Rust
    await loadInstrument(pathOrId);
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
        'O frontend requer Standalone (Tauri) ou VST3 (WebView2) para funcionar.',
      );
      return;
    }

    initLibraryService(svc);
    await loadLibraries();
  });
</script>

<div class="app-shell h-screen w-screen flex flex-col overflow-hidden bg-nexus-bg">
  <div class="skip-link">
    <a href="#main-content" class="sr-only focus:not-sr-only focus:absolute focus:top-4 focus:left-4 focus:z-50 focus:px-4 focus:py-2 focus:bg-nexus-accent focus:text-nexus-bg focus:rounded">
      Pular para o conteúdo principal
    </a>
  </div>

  <Header active={active} onNavigate={onNavigate} />

  <div id="shell-body" class="flex-1 flex overflow-hidden">
    <Sidebar active={active} onNavigate={onNavigate} />

    <main id="main-content" class="content flex-1 min-w-0 overflow-hidden bg-nexus-bg">
      {#if active === 'play'}
        <InstrumentPlayer onOpenLibrary={() => (active = 'library')} />
      {:else if active === 'library'}
        <LibraryBrowser
          onLibraryDblclick={() => {}}
          onAddLibrary={handleAddLibrary}
          onInstrumentLoad={handleInstrumentLoad}
        />
      {:else if active === 'browser'}
        <Browser onInstrumentLoad={handleInstrumentLoad} />
      {:else if active === 'settings'}
        <Settings />
      {:else}
        <div class="flex flex-col items-center justify-center h-full text-nexus-text-secondary">
          <p>Seção {active}</p>
        </div>
      {/if}
    </main>
  </div>

  <!-- Teclado MIDI — rodapé fixo, largura total (layout da especificação) -->
  <div class="midi-bar shrink-0 border-t border-nexus-border bg-nexus-surface flex items-center gap-4 px-4 h-[130px] flex-shrink-0">
    <div class="flex items-center gap-2 text-xs text-nexus-text-muted font-mono">
      <span class="w-8 text-center">MIDI</span>
      <span class="w-16 text-center">Omni</span>
    </div>
    <MidiKeyboard
      from={36}
      to={72}
      whiteKeyWidth={14}
      height={108}
      velocity={100}
      ariaLabel="Teclado MIDI — notas C2 a C6"
    />
  </div>
</div>

<style lang="postcss">
  @tailwind base;
  @tailwind components;
  @tailwind utilities;

  @layer base {
    .app-shell {
      font-family: 'Inter', system-ui, -apple-system, sans-serif;
      -webkit-font-smoothing: antialiased;
    }
    .content {
      height: 100%;
    }
    .midi-bar {
      height: 130px;
    }
  }
</style>
