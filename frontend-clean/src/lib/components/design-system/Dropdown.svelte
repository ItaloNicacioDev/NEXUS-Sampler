<script lang="ts">
  interface Props {
    label?: string;
    options: { value: string; label: string }[];
    value?: string;
    disabled?: boolean;
    onChange?: (value: string) => void;
    placeholder?: string;
  }

  let {
    label = '',
    options = [],
    value = '',
    disabled = false,
    onChange,
    placeholder = 'Selecione…',
  }: Props = $props();

  let open = $state(false);
  let filtered = $derived.by(() => options.filter((o) => o.label.toLowerCase().includes(value.toLowerCase())));

  function select(opt: { value: string; label: string }) {
    value = opt.value;
    open = false;
    if (onChange) onChange(value);
  }

  function toggle() {
    if (!disabled) open = !open;
  }
</script>

<div class="relative">
  {#if label}
    <label class="nexus-label">{label}</label>
  {/if}

  <div
    class="relative w-full"
    onclick={toggle}
  >
    <div class="nexus-input flex items-center justify-between cursor-pointer">
      <span class="truncate pr-2">{value || placeholder}</span>
      <svg
        class={`h-4 w-4 shrink-0 transition-transform duration-150 ${open ? 'rotate-180' : ''}`}
        xmlns="http://www.w3.org/2000/svg"
        fill="none"
        viewBox="0 0 24 24"
        stroke="currentColor"
      >
        <path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M19 9l-7 7-7-7" />
      </svg>
    </div>

    {#if open}
      <div class="absolute z-50 mt-1 w-full bg-nexus-surface border border-nexus-border rounded-md shadow-lg max-h-60 overflow-y-auto nexus-scrollbar">
        {#if filtered.length === 0}
          <div class="px-3 py-2 text-xs text-nexus-text-muted">Sem resultados</div>
        {/if}
        {#each filtered as opt}
          <div
            role="button"
            tabindex="0"
            aria-label={opt.label}
            class="px-3 py-2 text-sm cursor-pointer hover:bg-nexus-surface-hover transition-colors duration-100 select-none"
            class:bg-nexus-surface-active={opt.value === value}
            onclick={() => select(opt)}
          >
            {opt.label}
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>
