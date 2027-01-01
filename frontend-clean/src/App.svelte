<script lang="ts">
  import { onMount } from 'svelte';
  import Header from './lib/components/layout/Header.svelte';
  import Sidebar from './lib/components/layout/Sidebar.svelte';
  import ContentArea from './lib/components/layout/ContentArea.svelte';
  import LibraryBrowser from './lib/components/library/LibraryBrowser.svelte';

  let active = 'play';

  function onNavigate(section: string) {
    active = section;
  }

  async function handleLibraryDblclick(libraryId: string) {
    console.log('Biblioteca selecionada:', libraryId);
  }

  async function handleAddLibrary() {
    console.log('Adicionar pasta de biblioteca');
  }

  onMount(() => {
    // Servidor será inicializado quando o adaptador Tauri/WebView2 estiver pronto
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
