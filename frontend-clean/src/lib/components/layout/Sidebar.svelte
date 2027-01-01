<script lang="ts">
  import NavigationItem from '../design-system/NavigationItem.svelte';

  interface Props {
    active?: string;
    onNavigate?: (section: string) => void;
  }

  let {
    active = 'play',
    onNavigate,
  }: Props = $props();

  const navItems = [
    { label: 'Play', value: 'play', icon: '▶' },
    { label: 'Biblioteca', value: 'library', icon: '📚' },
    { label: 'Browser', value: 'browser', icon: '🔍' },
    { label: 'Favoritos', value: 'favorites', icon: '★' },
    { label: 'Recentes', value: 'recents', icon: '↻' },
    { label: 'Configurações', value: 'settings', icon: '⚙' },
  ];
</script>

<aside class="w-64 border-r border-nexus-border bg-nexus-surface flex flex-col shrink-0">
  <div class="p-4 border-b border-nexus-border">
    <div class="flex items-center gap-2 mb-4">
      <div class="h-5 w-5 rounded bg-nexus-accent flex items-center justify-center text-nexus-bg text-[10px] font-bold">N</div>
      <span class="text-sm font-semibold text-nexus-text">NEXUS</span>
    </div>
    <div class="flex items-center gap-2">
      <input class="nexus-input w-full" placeholder="Buscar instrumentos…" />
    </div>
  </div>

  <nav class="flex-1 overflow-y-auto nexus-scrollbar p-2 space-y-1">
    {#each navItems as item}
      <NavigationItem
        selected={active === item.value}
        label={item.label}
        onClick={() => {
          active = item.value;
          onNavigate?.(item.value);
        }}
      />
    {/each}
  </nav>

  <div class="p-4 border-t border-nexus-border">
    <div class="flex items-center gap-2 text-xs text-nexus-text-muted">
      <div class="h-2 w-2 rounded-full bg-nexus-success"></div>
      <span>Conectado</span>
    </div>
  </div>
</aside>
