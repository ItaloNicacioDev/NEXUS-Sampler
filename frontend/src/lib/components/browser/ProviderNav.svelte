<script lang="ts">
  import NavigationItem from '../design-system/NavigationItem.svelte';

  interface Provider {
    value: string;
    label: string;
    icon: string;
    formats: string[];
  }

  interface Props {
    providers: Provider[];
    selected: string;
    onSelect: (value: string) => void;
  }

  let { providers, selected, onSelect }: Props = $props();

  function formatCountLabel(provider: Provider): string {
    return `${provider.formats.join(', ')}`;
  }
</script>

<div class="flex flex-col space-y-1">
  {#each providers as provider}
    <NavigationItem
      selected={selected === provider.value}
      label={provider.label}
      icon={provider.icon}
      onClick={() => onSelect(provider.value)}
    />
  {/each}
</div>

<style>
  .provider-nav {
    height: 100%;
  }
</style>
