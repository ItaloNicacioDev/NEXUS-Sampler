<script lang="ts">
  interface Props {
    label?: string;
    checked?: boolean;
    disabled?: boolean;
    onChange?: (checked: boolean) => void;
  }

  let {
    label = '',
    checked = false,
    disabled = false,
    onChange,
  }: Props = $props();

  function toggle() {
    if (!disabled && onChange) {
      checked = !checked;
      onChange(checked);
    }
  }
</script>

<label class="flex items-center gap-2 cursor-pointer select-none disabled:opacity-50 disabled:cursor-not-allowed transition-colors duration-150">
  <input
    type="checkbox"
    class="sr-only peer"
    checked={checked}
    disabled={disabled}
    onchange={toggle}
  />
  <div class="w-5 h-5 rounded-md border border-nexus-border text-nexus-accent flex items-center justify-center peer-checked:bg-nexus-accent peer-checked:border-nexus-accent transition-colors duration-150">
    {#if checked}
      <svg class="h-3 w-3 text-white" fill="none" viewBox="0 0 24 24" stroke="currentColor">
        <path strokeLinecap="round" strokeLinejoin="round" strokeWidth="3" d="M5 13l4 4L19 7" />
      </svg>
    {/if}
  </div>
  {#if label}
    <span class="text-sm text-nexus-text">{label}</span>
  {/if}
</label>
