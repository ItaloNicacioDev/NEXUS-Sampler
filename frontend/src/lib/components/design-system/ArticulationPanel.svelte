<script lang="ts">
  interface Props {
    /** Nomes das articulações disponibilizadas pelo instrumento carregado. */
    articulations: string[];
    /** Nome da articulação atualmente ativa. */
    active?: string | null;
    onChange?: (name: string) => void;
    disabled?: boolean;
  }

  let {
    articulations = [],
    active = null,
    onChange,
    disabled = false,
  }: Props = $props();

  function select(name: string): void {
    if (disabled) return;
    onChange?.(name);
  }
</script>

<div class="articulation-panel" role="radiogroup" aria-label="Articulações">
  {#if articulations.length === 0}
    <div class="articulation-empty text-nexus-text-muted text-sm">
      Sem articulações definidas pelo instrumento
    </div>
  {/else}
    {#each articulations as name}
      <button
        class="articulation-btn"
        class:active={active === name}
        role="radio"
        aria-pressed={active === name}
        aria-label={name}
        disabled={disabled}
        onclick={() => select(name)}
      >
        <span class="articulation-name text-xs">{name}</span>
        {#if active === name}
          <span class="articulation-dot"></span>
        {/if}
      </button>
    {/each}
  {/if}
</div>

<style>
  .articulation-panel {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }

  .articulation-empty {
    padding: 8px 0;
  }

  .articulation-btn {
    position: relative;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 10px;
    border: 1px solid rgb(var(--color-nexus-border));
    border-radius: var(--radius-nexus-md);
    background: rgb(var(--color-nexus-surface));
    color: rgb(var(--color-nexus-text-secondary));
    font-size: 12px;
    cursor: pointer;
    transition: all 120ms cubic-bezier(0.4, 0, 0.2, 1);
    user-select: none;
  }

  .articulation-btn:hover {
    border-color: rgb(var(--color-nexus-border-focus));
    color: rgb(var(--color-nexus-text));
    background: rgb(var(--color-nexus-surface-hover));
  }

  .articulation-btn:focus-visible {
    outline: 2px solid rgb(var(--color-nexus-accent));
    outline-offset: 2px;
  }

  .articulation-btn.active {
    border-color: rgb(var(--color-nexus-accent));
    background: rgb(var(--color-nexus-accent));
    color: rgb(var(--color-nexus-bg));
    box-shadow: 0 0 0 1px rgb(var(--color-nexus-accent));
  }

  .articulation-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .articulation-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: rgb(var(--color-nexus-bg));
    display: inline-block;
  }
</style>
