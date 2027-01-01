<script lang="ts">
  import NavigationItem from '../design-system/NavigationItem.svelte';
  import StatusIndicator from '../design-system/StatusIndicator.svelte';

  interface Props {
    active?: string;
    onNavigate?: (section: string) => void;
  }

  let {
    active = 'play',
    onNavigate,
  }: Props = $props();

  const navItems = [
    { label: 'Play', value: 'play', icon: '<path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M14.752 11.168l-3.197-2.132A1 1 0 0010 9.87v4.263a1 1 0 001.555.832l3.197-2.132a1 1 0 000-1.664z" />' },
    { label: 'Biblioteca', value: 'library', icon: '<path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M19 11H5m14 0a2 2 0 012 2v6a2 2 0 01-2 2H5a2 2 0 01-2-2v-6a2 2 0 012-2m14 0V9a2 2 0 00-2-2M5 11V9a2 2 0 00-2-2m0 0V5a2 2 0 012-2h12a2 2 0 012 2v4a2 2 0 01-2 2" />' },
    { label: 'Browser', value: 'browser', icon: '<path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M3 7v10a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H5a2 2 0 00-2 2z" />' },
    { label: 'Configurações', value: 'settings', icon: '<path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573z" />' },
  ];
</script>

<header class="h-14 border-b border-nexus-border bg-nexus-surface flex items-center justify-between px-4 shrink-0 z-20">
  <div class="flex items-center gap-3">
    <div class="h-6 w-6 rounded bg-nexus-accent flex items-center justify-center text-nexus-bg text-xs font-bold">
      N
    </div>
    <span class="text-lg font-bold text-nexus-text tracking-tight">NEXUS</span>
    <span class="text-xs text-nexus-text-muted">Sampler</span>
  </div>

  <nav class="flex items-center gap-1">
    {#each navItems as item}
      <NavigationItem
        selected={active === item.value}
        label={item.label}
        icon={item.icon}
        onClick={() => {
          active = item.value;
          onNavigate?.(item.value);
        }}
      />
    {/each}
  </nav>

  <div class="flex items-center gap-2">
    <StatusIndicator status="active" size="sm" label="Áudio ativo" />
  </div>
</header>
