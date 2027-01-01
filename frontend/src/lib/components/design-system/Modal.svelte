<script lang="ts">
  interface Props {
    open?: boolean;
    title?: string;
    onClose?: () => void;
    children?: any;
  }

  let {
    open = false,
    title = '',
    onClose,
    children,
  }: Props = $props();
</script>

{#if open}
  <div class="fixed inset-0 z-modal flex items-center justify-center bg-nexus-backdrop backdrop-blur-sm" onclick={onClose}>
    <div
      class="nexus-panel max-w-lg w-full mx-4 shadow-xl"
      onclick={(e) => e.stopPropagation()}
    >
      {#if title}
        <div class="px-4 py-3 border-b border-nexus-border flex items-center justify-between">
          <h3 class="text-lg font-semibold text-nexus-text">{title}</h3>
          <IconButton variant="ghost" size="sm" label="Fechar" onClick={onClose}>
            <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor">
              <path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M6 18L18 6M6 6l12 12" />
            </svg>
          </IconButton>
        </div>
      {/if}
      <div class="p-4">{@render children?.()}</div>
    </div>
  </div>
{/if}
