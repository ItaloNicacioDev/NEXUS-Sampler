<script lang="ts">
  import StatusIndicator from '../design-system/StatusIndicator.svelte';

  interface Props {
    library: import('../../services/libraryService').LibraryInfo;
    onDblclick?: (id: string) => void;
  }

  let { library, onDblclick }: Props = $props();

  function handleDblclick() {
    if (onDblclick) {
      onDblclick(library.id);
    }
  }

  function getCoverInitial(library: import('../../services/libraryService').LibraryInfo): string {
    return library.name.charAt(0).toUpperCase();
  }
</script>

<div
  class="library-card group relative overflow-hidden rounded-lg border border-nexus-border bg-nexus-surface transition-all duration-200 hover:border-nexus-accent/50 hover:shadow-md cursor-pointer"
  ondblclick={handleDblclick}
  role="button"
  tabindex="0"
  aria-label={`Abrir biblioteca ${library.name}`}
  onkeydown={(e: KeyboardEvent) => {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      handleDblclick();
    }
  }}
>
  <!-- Capa da biblioteca -->
  <div class="library-cover relative aspect-[4/3] overflow-hidden bg-nexus-surface-hover">
    {#if library.coverUrl}
      <img
        class="cover-img w-full h-full object-cover transition-opacity duration-300 group-hover:opacity-95"
        src={library.coverUrl}
        alt={`Capa de ${library.name}`}
        loading="lazy"
        onerror={(e) => {
          const target = e.target as HTMLImageElement;
          (target as any).style.display = 'none';
        }}
      />
    {:else}
      <div class="cover-placeholder w-full h-full flex flex-col items-center justify-center text-nexus-text-muted">
        <div class="w-16 h-16 rounded bg-nexus-border flex items-center justify-center text-nexus-text-secondary text-2xl font-semibold mb-2">
          {getCoverInitial(library)}
        </div>
        <span class="text-xs uppercase tracking-wider">Sem capa</span>
      </div>
    {/if}

    <!-- Overlay de status -->
    <div class="absolute top-2 right-2">
      {#if library.status === 'indexing'}
        <StatusIndicator status="active" size="sm" label="Indexando" />
      {:else if library.status === 'error'}
        <StatusIndicator status="error" size="sm" label="Erro" />
      {:else if library.status === 'unavailable'}
        <StatusIndicator status="warning" size="sm" label="Indisp." />
      {:else}
        <StatusIndicator status="success" size="sm" label="Instalado" />
      {/if}
    </div>

    <!-- Overlay de contagem de instrumentos -->
    <div class="absolute bottom-2 left-2 bg-nexus-bg/80 backdrop-blur px-2 py-1 rounded text-xs font-medium text-nexus-text">
      {library.instrumentCount} {library.instrumentCount === 1 ? 'instrumento' : 'instrumentos'}
    </div>
  </div>

  <!-- Informações -->
  <div class="p-3">
    <h3 class="library-name font-semibold text-nexus-text truncate mb-1" title={library.name}>
      {library.name}
    </h3>
    <div class="flex items-center gap-1">
      <span class="library-creator text-xs text-nexus-text-secondary truncate" title={library.creator}>
        {library.creator}
      </span>
      <span class="library-format text-[10px] font-medium text-nexus-accent bg-nexus-accent/10 px-1.5 py-0.5 rounded">
        {library.format}
      </span>
    </div>
  </div>

  <!-- Efeito hover sutil -->
  <div class="absolute inset-0 bg-nexus-accent/0 group-hover:bg-nexus-accent/5 transition-colors duration-200 pointer-events-none"></div>
</div>

<style>
  .library-card {
    display: block;
  }

  .cover-img {
    display: block;
  }

  .library-card:focus-visible {
    outline: 2px solid var(--color-nexus-accent);
    outline-offset: 2px;
  }
</style>
