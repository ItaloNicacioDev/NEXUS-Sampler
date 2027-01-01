<script lang="ts">
  interface Props {
    active?: string;
  }

  let { active = 'play' }: Props = $props();
</script>

<main class="flex-1 overflow-y-auto nexus-scrollbar p-6 bg-nexus-bg">
  <div class="max-w-7xl mx-auto">
    {#if active === 'play'}
      <div class="text-nexus-text text-xl font-semibold mb-6">Play — Ambiente de Reprodução</div>
      <div class="nexus-panel p-6">
        <p class="text-nexus-text-secondary">Selecione um instrumento na Biblioteca para começar.</p>
      </div>
    {:else if active === 'library'}
      <div class="text-nexus-text text-xl font-semibold mb-6">Biblioteca</div>
      <div class="nexus-panel p-6">
        <p class="text-nexus-text-secondary">Grade de bibliotecas será renderizada aqui.</p>
      </div>
    {:else if active === 'browser'}
      <div class="text-nexus-text text-xl font-semibold mb-6">Browser</div>
      <div class="nexus-panel p-6">
        <p class="text-nexus-text-secondary">Navegador multiformato será renderizado aqui.</p>
      </div>
    {:else if active === 'settings'}
      <div class="text-nexus-text text-xl font-semibold mb-6">Configurações</div>
      <div class="nexus-panel p-6">
        <p class="text-nexus-text-secondary">Painel de configurações será renderizado aqui.</p>
      </div>
    {:else}
      <div class="text-nexus-text text-xl font-semibold mb-6">{active}</div>
    {/if}
  </div>
</main>
