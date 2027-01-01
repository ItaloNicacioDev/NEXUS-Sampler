<script lang="ts">
  interface Props {
    selected?: boolean;
    label?: string;
    onClick?: () => void;
  }

  let {
    selected = false,
    label = '',
    onClick,
  }: Props = $props();
</script>

<div
  class={`px-3 py-1.5 rounded-md text-sm transition-all duration-150 ${selected ? 'bg-nexus-surface-active text-nexus-accent border border-nexus-accent' : 'text-nexus-text-secondary hover:bg-nexus-surface-hover hover:text-nexus-text border-transparent'}`}
  onclick={() => onClick?.()}
>
  {label}
</div>
