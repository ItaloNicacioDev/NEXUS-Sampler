<script lang="ts">
  import LibraryCard from './LibraryCard.svelte';

  interface Props {
    libraries: import('../../services/libraryService').LibraryInfo[];
    onLibraryDblclick?: (id: string) => void;
  }

  let { libraries, onLibraryDblclick }: Props = $props();
</script>

<div
  class="library-grid grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-4"
  role="grid"
  aria-label="Grade de bibliotecas"
>
  {#each libraries as lib}
    <div role="gridcell">
      <LibraryCard {lib} onDblclick={() => onLibraryDblclick?.(lib.id)} />
    </div>
  {:else}
    <div class="col-span-full text-center py-12 text-nexus-text-muted">
      <p>Nenhuma biblioteca encontrada</p>
    </div>
  {/each}
</div>
