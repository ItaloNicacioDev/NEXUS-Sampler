<script lang="ts">
  interface Props {
    title?: string;
    description?: string;
    icon?: string;
    actions?: any;
  }

  let {
    title = 'Nenhum resultado',
    description = '',
    icon,
    actions,
  }: Props = $props();
</script>

<div class="nexus-panel p-8 text-center">
  {#if icon}
    <div class="mx-auto mb-4 h-12 w-12 opacity-30">{@html icon}</div>
  {/if}
  <h3 class="text-lg font-semibold text-nexus-text mb-1">{title}</h3>
  {#if description}
    <p class="text-sm text-nexus-text-secondary mb-6">{description}</p>
  {/if}
  {#if actions}
    <div class="mt-6">{@html actions}</div>
  {/if}
</div>
