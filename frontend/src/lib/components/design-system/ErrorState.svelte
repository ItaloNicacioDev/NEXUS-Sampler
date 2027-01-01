<script lang="ts">
  interface Props {
    title?: string;
    description?: string;
    onRetry?: () => void;
    icon?: string;
  }

  let {
    title = 'Erro',
    description = 'Ocorreu um erro inesperado.',
    onRetry,
    icon,
  }: Props = $props();
</script>

<div class="nexus-panel p-8 text-center border-nexus-error/20">
  {#if icon}
    <div class="mx-auto mb-4 h-12 w-12 text-nexus-error opacity-80">{@html icon}</div>
  {/if}
  <h3 class="text-lg font-semibold text-nexus-text mb-1">{title}</h3>
  <p class="text-sm text-nexus-text-secondary mb-4">{description}</p>
  {#if onRetry}
    <Button variant="secondary" onClick={onRetry}>Tentar novamente</Button>
  {/if}
</div>
