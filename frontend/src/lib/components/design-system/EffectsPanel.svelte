<script lang="ts">
  import Knob from './Knob.svelte';
  import Toggle from './Toggle.svelte';

  interface EffectSlot {
    id: string;
    name: string;
  }

  interface CcMapping {
    cc_number: number;
    parameter_name: string;
    min_value: number;
    max_value: number;
  }

  interface Props {
    /** Módulos de efeito suportados pelo engine (definidos em crates/nexus-effects-engine). */
    effects: EffectSlot[];
    /** Estados de bypass por ID do efeito (true = bypassado/desligado). */
    bypassed?: Record<string, boolean>;
    /** Mapeamentos CC reais da definição do instrumento carregado. */
    ccMappings: CcMapping[];
    onBypassToggle?: (effectId: string, bypassed: boolean) => void;
    onCcChange?: (ccNumber: number, value: number) => void;
    disabled?: boolean;
  }

  let {
    effects = [],
    bypassed = {},
    ccMappings = [],
    onBypassToggle,
    onCcChange,
    disabled = false,
  }: Props = $props();

  // Parâmetros CC por valor atual (estado local do frontend; o engine ainda não
  // expõe comando de gravação de parâmetros por IPC — controle local por CC).
  let ccValues = $state<Record<number, number>>({});

  $effect(() => {
    const map: Record<number, number> = {};
    ccMappings.forEach((m) => (map[m.cc_number] = 0.5));
    ccValues = map;
  });

  function isBypassed(id: string): boolean {
    return !!bypassed[id];
  }

  function toggleBypass(id: string): void {
    if (disabled) return;
    onBypassToggle?.(id, !isBypassed(id));
  }

  function handleCcChange(cc: number, change: { value: number; formatted: string }): void {
    ccValues[cc] = change.value;
    onCcChange?.(cc, change.value);
  }

  // Efeitos do engine NEXUS (arquitetura: crates/nexus-effects-engine).
  const DEFAULT_EFFECTS: EffectSlot[] = [
    { id: 'eq', name: 'Equalizador' },
    { id: 'compressor', name: 'Compressor' },
    { id: 'limiter', name: 'Limitador' },
    { id: 'reverb', name: 'Reverberação' },
    { id: 'delay', name: 'Delay' },
    { id: 'chorus', name: 'Chorus' },
    { id: 'flanger', name: 'Flanger' },
    { id: 'phaser', name: 'Phaser' },
    { id: 'distortion', name: 'Distorção' },
    { id: 'saturation', name: 'Saturação' },
  ];

  let slots = $derived.by(() => (effects.length > 0 ? effects : DEFAULT_EFFECTS));
</script>

<div class="effects-panel">
  <div class="effects-header">
    <h3 class="effects-title text-sm font-semibold text-nexus-text">Efeitos</h3>
    <span class="effects-count text-xs text-nexus-text-muted">
      {slots.filter((s) => !isBypassed(s.id)).length} de {slots.length} ativo(s)
    </span>
  </div>

  <div class="effects-grid grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-5 gap-3">
    {#each slots as slot}
      <div class="effect-card nexus-panel p-3 flex flex-col items-center justify-between">
        <div class="effect-toggle flex items-center gap-2 w-full cursor-pointer" role="switch" aria-checked={!isBypassed(slot.id)} onclick={() => toggleBypass(slot.id)}>
          <Toggle
            checked={!isBypassed(slot.id)}
            disabled={disabled}
            onChange={() => toggleBypass(slot.id)}
          />
          <span class="text-xs font-medium text-nexus-text">{slot.name}</span>
        </div>
        <div class="effect-led" class:bg-nexus-success={!isBypassed(slot.id)} class:bg-nexus-text-muted={isBypassed(slot.id)}></div>
      </div>
    {/each}
  </div>

  {#if ccMappings.length > 0}
    <div class="mt-5">
      <h4 class="text-xs font-bold text-nexus-text-secondary uppercase tracking-tighter mb-3">
        Parâmetros CC do instrumento
      </h4>
      <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
        {#each ccMappings as mapping}
          <div class="cc-control">
            <div class="flex justify-between mb-1">
              <span class="text-xs text-nexus-text-secondary">{mapping.parameter_name}</span>
              <span class="cc-value text-[10px] font-mono text-nexus-text">
                {Math.round(ccValues[mapping.cc_number] * 127)} / 127
              </span>
            </div>
            <Knob
              value={ccValues[mapping.cc_number]}
              min={0}
              max={1}
              step={0.01}
              name="CC {mapping.cc_number}"
              unit=""
              size={64}
              onChange={(change) => handleCcChange(mapping.cc_number, change)}
              disabled={disabled}
            />
          </div>
        {/each}
      </div>
    </div>
  {/if}
</div>

<style>
  .effects-panel {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .effects-header {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
  }

  .effect-card {
    height: 78px;
  }

  .effect-toggle {
    justify-content: space-between;
  }

  .effect-toggle span {
    user-select: none;
  }

  .effect-led {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    box-shadow: 0 0 6px currentColor;
  }

  .cc-control {
    display: flex;
    flex-direction: column;
    align-items: center;
  }

  .cc-value {
    opacity: 0.7;
  }
</style>
