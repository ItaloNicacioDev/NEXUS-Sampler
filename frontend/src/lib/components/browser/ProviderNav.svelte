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

  let imageErrors = $state<Record<string, boolean>>({});

  const providerImage: Record<string, string> = {
    samples: '/providers/samples.webp',
    sfz: '/providers/sfz.webp',
    kontakt: '/providers/kontakt.webp',
    eastwest: '/providers/eastwest.webp',
    decent_sampler: '/providers/decent-sampler.webp',
  };

  function formatCountLabel(provider: Provider): string {
    return `${provider.formats.join(', ')}`;
  }
</script>

<div class="flex flex-col space-y-1">
  {#each providers as provider}
    <button
      class="provider-btn"
      class:active={selected === provider.value}
      role="button"
      aria-pressed={selected === provider.value}
      onclick={() => onSelect(provider.value)}
    >
      <img
        class="provider-img"
        src={providerImage[provider.value] ?? ''}
        alt=""
        onerror={(e) => {
          imageErrors = { ...imageErrors, [provider.value]: true };
          (e.target as HTMLImageElement).style.display = 'none';
        }}
      />
      <span class="provider-icon" class:hidden={!imageErrors[provider.value]}>{@html provider.icon}</span>
      <div class="provider-text">
        <span class="provider-label">{provider.label}</span>
        <span class="provider-hint">{formatCountLabel(provider)}</span>
      </div>
    </button>
  {/each}
</div>

<style>
  .provider-btn {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 10px 12px;
    border: 1px solid rgb(var(--color-nexus-border));
    border-radius: var(--radius-nexus-md);
    background: transparent;
    color: rgb(var(--color-nexus-text-secondary));
    text-align: left;
    cursor: pointer;
    transition: all 120ms cubic-bezier(0.4, 0, 0.2, 1);
  }

  .provider-btn:hover {
    background: rgb(var(--color-nexus-surface-hover));
    color: rgb(var(--color-nexus-text));
    border-color: rgb(var(--color-nexus-border-focus));
  }

  .provider-btn.active {
    background: rgb(var(--color-nexus-surface-active));
    color: rgb(var(--color-nexus-text));
    border-color: rgb(var(--color-nexus-accent));
    box-shadow: inset 3px 0 rgb(var(--color-nexus-accent));
  }

  .provider-btn:focus-visible {
    outline: 2px solid rgb(var(--color-nexus-accent));
    outline-offset: 2px;
  }

  .provider-img {
    width: 32px;
    height: 32px;
    object-fit: contain;
    border-radius: 3px;
    background: rgb(var(--color-nexus-bg));
    flex-shrink: 0;
  }

  .provider-icon {
    width: 32px;
    height: 32px;
    flex-shrink: 0;
    display: none;
  }

  .provider-btn:not(:has(.provider-img[src])) .provider-icon {
    display: block;
  }

  .provider-text {
    display: flex;
    flex-direction: column;
    line-height: 1.25;
  }

  .provider-label {
    font-size: 13px;
    font-weight: 600;
  }

  .provider-hint {
    font-size: 11px;
    color: rgb(var(--color-nexus-text-muted));
  }

  .provider-btn.active .provider-hint {
    color: rgb(var(--color-nexus-text-secondary));
  }
</style>
