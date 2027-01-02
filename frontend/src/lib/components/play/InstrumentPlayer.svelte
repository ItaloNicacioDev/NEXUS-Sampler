<script lang="ts">
  import { instrumentState } from '../stores/instrumentStore.ts';
  import { loadInstrument, unloadActiveInstrument } from '../stores/libraryStore.ts';
  import Knob from '../design-system/Knob.svelte';
  import ArticulationPanel from '../design-system/ArticulationPanel.svelte';
  import EffectsPanel from '../design-system/EffectsPanel.svelte';
  import Button from '../design-system/Button.svelte';
  import LoadingIndicator from '../design-system/LoadingIndicator.svelte';
  import EmptyState from '../design-system/EmptyState.svelte';
  import ErrorState from '../design-system/ErrorState.svelte';

  interface Props {
    onOpenLibrary?: () => void;
  }

  let { onOpenLibrary }: Props = $props();

  type ParamSpec = {
    id: string;
    name: string;
    unit: string;
    min: number;
    max: number;
    step: number;
    format: (v: number) => string;
    init: (def: import('../services/libraryService.ts').InstrumentDefinition) => number | null;
  };

  // ------------------------------------------------------------------
  // Estado reativo do instrumento ativo
  // ------------------------------------------------------------------

  let active = $derived(instrumentState.activeInstrument);
  let definition = $derived(instrumentState.activeDefinition);
  let loadState = $derived(instrumentState.loadState);

  // Valor normalizado (0..1) de cada controle. Estado local do frontend;
  // o engine Rust ainda não expõe comando de gravação de parâmetros por IPC,
  // então os controles operam localmente sobre os valores da definição real.
  let params = $state<Record<string, number>>({});

  // Biblioteca do instrumento (para resolver a capa).
  let libraries = $derived(instrumentState.libraries);
  let library = $derived.by(() =>
    active?.libraryId ? libraries.find((l) => l.id === active!.libraryId) : undefined,
  );

  function coverUrl(): string | undefined {
    return library?.coverUrl ?? undefined;
  }

  function paramSpecs(def: import('../services/libraryService.ts').InstrumentDefinition | null): ParamSpec[] {
    const pp = def?.playback_params;
    const spec: ParamSpec[] = [
      {
        id: 'volume',
        name: 'Volume',
        unit: '%',
        min: 0,
        max: 200,
        step: 1,
        format: (v) => `${Math.round(v)}%`,
        init: () => (pp ? pp.volume * 100 : 100),
      },
      {
        id: 'pan',
        name: 'Pan',
        unit: '',
        min: -100,
        max: 100,
        step: 1,
        format: (v) => {
          if (v < 0) return `${Math.abs(v)}% L`;
          if (v > 0) return `${v}% R`;
          return 'Centro';
        },
        init: () => (pp ? pp.pan * 100 : 0),
      },
      {
        id: 'tune',
        name: 'Tune',
        unit: ' cents',
        min: -100,
        max: 100,
        step: 1,
        format: (v) => `${v >= 0 ? '+' : ''}${v}`,
        init: () => (pp ? pp.tune * 100 : 0),
      },
      {
        id: 'transpose',
        name: 'Transpose',
        unit: ' st',
        min: -24,
        max: 24,
        step: 1,
        format: (v) => `${v >= 0 ? '+' : ''}${v}`,
        init: () => (pp ? pp.transpose : 0),
      },
      {
        id: 'attack',
        name: 'Attack',
        unit: ' s',
        min: 0,
        max: 10,
        step: 0.1,
        format: (v) => v.toFixed(1),
        init: () => 0,
      },
      {
        id: 'decay',
        name: 'Decay',
        unit: ' s',
        min: 0,
        max: 10,
        step: 0.1,
        format: (v) => v.toFixed(1),
        init: () => 0,
      },
      {
        id: 'sustain',
        name: 'Sustain',
        unit: '%',
        min: 0,
        max: 100,
        step: 1,
        format: (v) => `${Math.round(v)}%`,
        init: () => 100,
      },
      {
        id: 'release',
        name: 'Release',
        unit: ' s',
        min: 0,
        max: 10,
        step: 0.1,
        format: (v) => v.toFixed(1),
        init: () => 0,
      },
      {
        id: 'polyphony',
        name: 'Polifonia',
        unit: '',
        min: 1,
        max: 256,
        step: 1,
        format: (v) => `${Math.round(v)}`,
        init: () => (pp ? pp.polyphony : 16),
      },
      {
        id: 'glide',
        name: 'Glide',
        unit: ' s',
        min: 0,
        max: 2,
        step: 0.01,
        format: (v) => v.toFixed(2),
        init: () => (pp ? pp.glide_secs : 0),
      },
      {
        id: 'unison',
        name: 'Unison',
        unit: ' vozes',
        min: 1,
        max: 8,
        step: 1,
        format: (v) => `${Math.round(v)}`,
        init: () => (pp ? pp.unison_voices : 1),
      },
    ];
    // Parâmetros adicionais disponibilizados pelo instrumento (CC mappings reais).
    def?.cc_mappings.forEach((m) => {
      spec.push({
        id: `cc_${m.cc_number}`,
        name: m.parameter_name,
        unit: '',
        min: m.min_value,
        max: m.max_value,
        step: (m.max_value - m.min_value) / 127 || 1,
        format: (v) => v.toFixed(m.step < 1 ? 2 : 0),
        init: () => m.min_value,
      });
    });
    return spec;
  }

  let specs = $derived.by(() => paramSpecs(definition));

  // Inicializa valores dos controis a partir da definição real carregada.
  $effect(() => {
    const next: Record<string, number> = {};
    specs.forEach((s) => {
      const raw = s.init(definition);
      const value = raw === null ? 0.5 : (raw - s.min) / (s.max - s.min);
      next[s.id] = Math.min(1, Math.max(0, value));
    });
    Object.assign(params, next);
  });

  // ------------------------------------------------------------------
  // Ações
  // ------------------------------------------------------------------

  async function handleLoad(path: string): void {
    await loadInstrument(path);
  }

  async function handleUnload(): void {
    await unloadActiveInstrument();
    Object.keys(params).forEach((k) => delete params[k]);
  }

  function handleParamChange(id: string, change: { value: number; formatted: string }): void {
    params[id] = change.value;
  }

  function realValue(id: string): number {
    const s = specs.find((x) => x.id === id);
    if (!s) return 0;
    return s.min + (params[id] ?? 0.5) * (s.max - s.min);
  }

  function loadErrorTitle(): string {
    return loadState.error ? 'Falha ao carregar instrumento' : 'Erro';
  }

  let emptyIcon = $derived(`<svg class="mx-auto h-12 w-12 opacity-30" fill="none" viewBox="0 0 24 24" stroke="currentColor"><path strokeLinecap="round" strokeLinejoin="round" strokeWidth="2" d="M12 6v6m0 0v6m0-6h6m-6 0H6" /></svg>`);
</script>

<div class="instrument-player h-full flex flex-col overflow-hidden bg-nexus-bg">
  {#if loadState.status === 'loading'}
    <div class="flex flex-col items-center justify-center h-full">
      <LoadingIndicator size="lg" message="Carregando instrumento…" />
    </div>
  {:else if loadState.status === 'failed'}
    <ErrorState
      title={loadErrorTitle()}
      description={loadState.error ?? 'O instrumento não pôde ser carregado.'}
      onRetry={() => {
        if (active?.filePath) handleLoad(active.filePath);
      }}
    />
  {:else if !active || !definition}
    <div class="flex flex-col items-center justify-center h-full">
      <EmptyState
        title="Nenhum instrumento carregado"
        description="Duplo-clique em um instrumento na Biblioteca ou no Browser para abri-lo aqui."
        icon={emptyIcon}
      />
      <div class="mt-6 flex gap-2">
        <Button variant="secondary" onclick={onOpenLibrary}>Abrir Biblioteca</Button>
      </div>
    </div>
  {:else}
    <!-- Cabeçalho do instrumento: capa, nome, biblioteca, criador, estado -->
    <div class="player-header shrink-0 bg-nexus-surface border-b border-nexus-border px-6 py-5 flex flex-col lg:flex-row lg:items-center lg:justify-between gap-4">
      <div class="flex items-center gap-4">
        <div class="player-cover relative aspect-[1/1] w-24 h-24 shrink-0 overflow-hidden rounded-md border border-nexus-border bg-nexus-surface-hover flex items-center justify-center">
          {#if coverUrl()}
            <img class="cover-img w-full h-full object-cover" src={coverUrl()} alt={`Capa de ${active.name}`} />
          {:else}
            <div class="w-14 h-14 rounded-md bg-nexus-border flex items-center justify-center text-nexus-text-secondary text-3xl font-bold">
              {active.name.charAt(0).toUpperCase()}
            </div>
          {/if}
        </div>
        <div>
          <div class="text-sm font-semibold text-nexus-text">{active.name}</div>
          <div class="text-xs text-nexus-text-secondary">
            {library?.name ?? 'Biblioteca desconhecida'} · {active.format}
          </div>
          <div class="text-xs text-nexus-text-muted">
            {active.libraryName ? `Criador: ${active.libraryName}` : '—'}
          </div>
        </div>
      </div>

      <div class="flex items-center gap-3">
        <span class="player-state text-xs font-medium px-2 py-1 rounded border"
          class:bg-nexus-success/10={loadState.status === 'loaded'}
          class:text-nexus-success={loadState.status === 'loaded'}
          class:border-nexus-success/20={loadState.status === 'loaded'}
          class:bg-nexus-error/10={loadState.status === 'failed'}
          class:text-nexus-error={loadState.status === 'failed'}
          class:border-nexus-error/20={loadState.status === 'failed'}>
          {loadState.status === 'loaded' ? 'Carregado' : loadState.status === 'loading' ? 'Carregando…' : 'Inativo'}
        </span>
        {#if loadState.status === 'loaded'}
          <Button variant="danger" size="sm" onclick={handleUnload}>Descarregar</Button>
        {/else if loadState.status === 'failed'}
          <Button variant="secondary" size="sm" onclick={() => active?.filePath && handleLoad(active.filePath)}>Tentar novamente</Button>
        {/else}
          <Button variant="secondary" size="sm" disabled>Carregando…</Button>
        {/if}
      </div>
    </div>

    <!-- Controles de som: knobs -->
    <div class="player-controls flex-1 overflow-y-auto nexus-scrollbar p-5">
      <div class="controls-grid grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-4">
        {#each specs as spec}
          <div class="knob-cell flex flex-col items-center">
            <Knob
              value={params[spec.id] ?? 0.5}
              name={spec.name}
              unit={spec.unit}
              min={spec.min}
              max={spec.max}
              step={spec.step}
              format={spec.format}
              size={80}
              onChange={(change) => handleParamChange(spec.id, change)}
            />
          </div>
        {/each}
      </div>
    </div>

    <div class="grid grid-cols-1 lg:grid-cols-2 gap-5 p-5 border-t border-nexus-border">
      <!-- Articulações -->
      <div class="nexus-panel p-4 flex flex-col">
        <div class="flex justify-between items-center mb-3">
          <h3 class="text-sm font-semibold text-nexus-text">Articulações</h3>
          <span class="text-xs text-nexus-text-muted">{definition.articulations.length} disponível(is)</span>
        </div>
        <ArticulationPanel
          articulations={definition.articulations.map((a) => a.name)}
          active={null}
        />
      </div>

      <!-- Efeitos (módulos suportados pelo engine: crates/nexus-effects-engine) -->
      <EffectsPanel
        effects={[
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
        ]}
        ccMappings={definition.cc_mappings}
        disabled={false}
      />
    </div>
  {/if}
</div>

<style>
  .instrument-player {
    height: 100%;
    min-height: 0;
  }

  .player-header {
    height: 100%;
  }

  .cover-img {
    display: block;
  }

  .controls-grid {
    display: grid;
  }

  .knob-cell {
    min-width: 110px;
  }

  .player-state {
    font-variant-numeric: tabular-nums;
  }
</style>
