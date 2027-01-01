<script lang="ts">
  import Header from './lib/components/layout/Header.svelte';
  import Sidebar from './lib/components/layout/Sidebar.svelte';
  import ContentArea from './lib/components/layout/ContentArea.svelte';

  let active = 'play';

  function onNavigate(section: string) {
    active = section;
  }
</script>

<main class="nexus-app h-screen w-screen flex flex-col overflow-hidden">
  <Header active={active} onNavigate={onNavigate} />
  <div class="flex-1 flex overflow-hidden">
    <Sidebar active={active} onNavigate={onNavigate} />
    <ContentArea active={active} />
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
