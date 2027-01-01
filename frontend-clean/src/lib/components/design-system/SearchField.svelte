<script lang="ts">
  interface Props {
    value?: string;
    placeholder?: string;
    disabled?: boolean;
    onChange?: (value: string) => void;
  }

  let {
    value = '',
    placeholder = '',
    disabled = false,
    onChange,
  }: Props = $props();

  function handleInput(event: Event) {
    const target = event.target as HTMLInputElement;
    value = target.value;
    if (onChange) onChange(value);
  }
</script>

<div class="relative">
  <input
    class="nexus-input"
    type="text"
    value={value}
    placeholder={placeholder}
    disabled={disabled}
    oninput={handleInput}
  />
  <div class="absolute right-2 top-2.5 h-4 w-4 pointer-events-none opacity-50">
    <svg xmlns="http://www.w3.org/2000/svg" class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor">
      <path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
    </svg>
  </div>
</div>
