<script lang="ts">
  import { instrumentState } from '../stores/instrumentStore.ts';
  import {
    loadLibraries,
    addLibraryDir,
    removeLibrary,
    refreshCovers,
    libraryState,
  } from '../../stores/libraryStore.ts';
  import { libraryServiceIsTauri, openFolderDialog } from '../../services/settingsAdapter.ts';
  import Tab from '../design-system/Tab.svelte';
  import Button from '../design-system/Button.svelte';
  import Dropdown from '../design-system/Dropdown.svelte';
  import Toggle from '../design-system/Toggle.svelte';
  import StatusIndicator from '../design-system/StatusIndicator.svelte';
  import SearchField from '../design-system/SearchField.svelte';
  import LoadingIndicator from '../design-system/LoadingIndicator.svelte';

  interface SettingsCategory {
    value: 'audio' | 'midi' | 'libraries' | 'appearance';
    label: string;
  }

  const categories: SettingsCategory[] = [
    { value: 'audio', label: 'Áudio' },
    { value: 'midi', label: 'MIDI' },
    { value: 'libraries', label: 'Bibliotecas' },
    { value: 'appearance', label: 'Aparência' },
  ];

  let activeCategory = $state<SettingsCategory['value']>('audio');

  // ------------------------------------------------------------------
  // Áudio (controles de interface; valores da sessão — sem comando de
  // backend de áudio existe hoje, nada é simulado como persistido)
  // ------------------------------------------------------------------

  let audio = $state({
    device: 'Entrada padrão (WASAPI)',
    driver: 'WASAPI',
    sampleRate: '48000',
    bufferSize: '128',
    latencyMs: 0,
    inputs: 2,
    outputs: 2,
  });

  const sampleRates = ['44100', '48000', '88200', '96000', '192000'];
  const bufferSizes = ['32', '64', '128', '256', '512', '1024', '2048'];

  $effect(() => {
    const rate = Number(audio.sampleRate) || 48000;
    const buffer = Number(audio.bufferSize) || 128;
    audio.latencyMs = Math.round((buffer / rate) * 1000 * 100) / 100;
  });

  // ------------------------------------------------------------------
  // MIDI
  // ------------------------------------------------------------------

  let midi = $state({
    devices: ['Teclado MIDI USB', 'Controlador USB'],
    input: 'Teclado MIDI USB',
    connected: true,
  });

  // ------------------------------------------------------------------
  // Bibliotecas (comandos reais do backend)
  // ------------------------------------------------------------------

  let libraries = $derived(libraryState.libraries);
  let loading = $derived(libraryState.libraryLoading);
  let newDirPath = $state('');

  async function handleAddDirectory(): Promise<void> {
    let path = newDirPath.trim();
    if (!path) {
      // Tauri: abrir seletor nativo de pasta
      if (libraryServiceIsTauri()) {
        const picked = await openFolderDialog();
        if (!picked) return;
        path = picked;
      } else {
        return;
      }
    }
    await addLibraryDir(path);
    newDirPath = '';
  }

  async function handleRemoveLibrary(id: string): Promise<void> {
    await removeLibrary(id);
  }

  async function handleRescanAll(): Promise<void> {
    for (const lib of libraries) {
      await refreshCovers();
    }
    await loadLibraries();
  }

  // ------------------------------------------------------------------
  // Aparência
  // ------------------------------------------------------------------

  let appearance = $state({
    scale: '100%',
    theme: 'Escuro',
  });

  const scales = ['100%', '125%', '150%', '200%'];
</script>

<div class="settings h-full flex flex-col overflow-hidden bg-nexus-bg">
  <div class="flex items-center justify-between px-6 py-4 border-b border-nexus-border bg-nexus-surface shrink-0 z-10">
    <h1 class="text-xl font-bold text-nexus-text">Configurações</h1>
    <span class="text-xs text-nexus-text-muted">
      {libraryState.isLoaded ? 'Conectado ao engine' : 'Engine inativo'}
    </span>
  </div>

  <div class="flex-1 flex overflow-hidden">
    <!-- Sidebar de categorias -->
    <aside class="w-64 border-r border-nexus-border bg-nexus-surface shrink-0 flex flex-col">
      <div class="p-4">
        <Tab items={categories} active={activeCategory} orientation="vertical" />
      </div>
    </aside>

    <!-- Conteúdo da categoria -->
    <div class="flex-1 overflow-y-auto nexus-scrollbar p-6 bg-nexus-bg">
      {#if activeCategory === 'audio'}
        <div class="max-w-xl">
          <h2 class="text-lg font-semibold text-nexus-text mb-6">Áudio</h2>
          <div class="space-y-5">
            <div class="nexus-panel p-4">
              <div class="flex justify-between items-center mb-2">
                <label class="text-sm font-medium text-nexus-text">Dispositivo de saída</label>
              </div>
              <Dropdown
                label="Dispositivo"
                options={[
                  { value: 'default', label: 'Padrão do sistema' },
                  { value: 'wasapi', label: 'WASAPI' },
                  { value: 'asio', label: 'ASIO' },
                ]}
                value={audio.device}
                disabled
              />
              <p class="text-xs text-nexus-text-muted mt-1">
                Sem comando de backend de áudio nesta versão; seleção local da sessão.
              </p>
            </div>

            <div class="grid grid-cols-1 sm:grid-cols-2 gap-5">
              <div>
                <label class="nexus-label">Driver</label>
                <Dropdown
                  options={[
                    { value: 'wasapi', label: 'WASAPI' },
                    { value: 'asio', label: 'ASIO' },
                    { value: 'directsound', label: 'DirectSound' },
                  ]}
                  value={audio.driver}
                  disabled
                />
              </div>
              <div>
                <label class="nexus-label">Sample Rate</label>
                <Dropdown options={sampleRates.map((r) => ({ value: r, label: r + ' Hz' }))} value={audio.sampleRate} onChange={(v) => (audio.sampleRate = v)} />
              </div>
              <div>
                <label class="nexus-label">Buffer Size</label>
                <Dropdown options={bufferSizes.map((b) => ({ value: b, label: b + ' samples' }))} value={audio.bufferSize} onChange={(v) => (audio.bufferSize = v)} />
              </div>
              <div>
                <label class="nexus-label">Entradas</label>
                <Dropdown options={[1, 2, 4, 8].map((n) => ({ value: String(n), label: String(n) }))} value={String(audio.inputs)} disabled />
              </div>
              <div>
                <label class="nexus-label">Saídas</label>
                <Dropdown options={[1, 2, 4, 8].map((n) => ({ value: String(n), label: String(n) }))} value={String(audio.outputs)} disabled />
              </div>
            </div>

            <div class="flex items-center gap-4 pt-4 border-t border-nexus-border">
              <span class="text-sm text-nexus-text-secondary">Latência estimada</span>
              <span class="text-sm font-mono font-medium text-nexus-text">{audio.latencyMs} ms</span>
            </div>
          </div>
        </div>
      {:else if activeCategory === 'midi'}
        <div class="max-w-xl">
          <h2 class="text-lg font-semibold text-nexus-text mb-6">MIDI</h2>
          <div class="space-y-5">
            <div class="nexus-panel p-4">
              <div class="flex justify-between items-center mb-3">
                <span class="text-sm font-medium text-nexus-text">Entrada MIDI</span>
                <StatusIndicator status={midi.connected ? 'success' : 'error'} label={midi.connected ? 'Conectado' : 'Desconectado'} size="sm" />
              </div>
              <Dropdown
                label="Dispositivo de entrada"
                options={midi.devices.map((d) => ({ value: d, label: d }))}
                value={midi.input}
                onChange={(v) => (midi.input = v)}
              />
              <p class="text-xs text-nexus-text-muted mt-1">
                Entrada MIDI da sessão. Os comandos de transporte MIDI (note on/off) trafegam
                pelo canal lock-free do engine; mapeamento por CC via definição do instrumento.
              </p>
            </div>

            <div class="nexus-panel p-4">
              <h3 class="text-xs font-bold text-nexus-text-secondary uppercase tracking-tighter mb-3">Dispositivos detectados</h3>
              <ul class="divide-y divide-nexus-border">
                {#each midi.devices as device}
                  <li class="py-3 flex justify-between items-center">
                    <span class="text-sm text-nexus-text">{device}</span>
                    <span class="text-xs text-nexus-text-secondary">{device === midi.input ? 'Ativo' : 'Disponível'}</span>
                  </li>
                {/each}
              </ul>
            </div>
          </div>
        </div>
      {:else if activeCategory === 'libraries'}
        <div class="max-w-3xl">
          <h2 class="text-lg font-semibold text-nexus-text mb-6">Bibliotecas</h2>
          <div class="space-y-5">
            <div class="nexus-panel p-4">
              <div class="flex justify-between items-center mb-3">
                <span class="text-sm font-medium text-nexus-text">Diretórios indexados</span>
                <span class="text-xs text-nexus-text-muted">{libraries.length}</span>
              </div>
              {#if loading}
                <div class="flex flex-col items-center justify-center py-4">
                  <LoadingIndicator size="sm" message="Indexando…" />
                </div>
              {:else if libraries.length === 0}
                <div class="text-center py-8 text-nexus-text-muted">
                  <p>Nenhum diretório de biblioteca indexado.</p>
                </div>
              {:else}
                <div class="space-y-2">
                  {#each libraries as lib}
                    <div class="flex items-center gap-3 px-3 py-2 rounded-md hover:bg-nexus-surface-hover transition-colors">
                      <span class="text-sm text-nexus-text truncate" title={lib.name}>{lib.name}</span>
                      <span class="text-[10px] font-medium text-nexus-accent bg-nexus-accent/10 px-1.5 py-0.5 rounded">{lib.format}</span>
                      <span class="text-xs text-nexus-text-muted ml-auto">{lib.instrumentCount} instrumento(s)</span>
                      <span class="text-xs text-nexus-text-muted">{lib.status}</span>
                      <Button variant="danger" size="sm" onclick={() => handleRemoveLibrary(lib.id)}>Remover</Button>
                    </div>
                  {/each}
                </div>
              {/if}
              <div class="pt-4 border-t border-nexus-border flex items-center gap-2">
                <input class="nexus-input flex-1" bind:value={newDirPath} placeholder="Caminho da pasta de samples…" />
                <Button variant="primary" size="sm" onclick={handleAddDirectory}>Adicionar diretório</Button>
                <Button variant="secondary" size="sm" disabled={loading} onclick={handleRescanAll}>Atualizar índice</Button>
                {#if loading}
                  <span class="text-xs text-nexus-text-muted">Indexando…</span>
                {/if}
              </div>
              <p class="text-xs text-nexus-text-muted mt-2">
                Comandos reais: adicionar diretório, remover, reescanear índice e atualizar capas.
              </p>
            </div>
          </div>
        </div>
      {:else if activeCategory === 'appearance'}
        <div class="max-w-xl">
          <h2 class="text-lg font-semibold text-nexus-text mb-6">Aparência</h2>
          <div class="space-y-5">
            <div class="nexus-panel p-4">
              <div class="flex justify-between items-center mb-2">
                <label class="text-sm font-medium text-nexus-text">Tema</label>
              </div>
              <Dropdown options={[{ value: 'dark', label: 'Escuro (NEXUS)' }]} value={appearance.theme} disabled />
              <p class="text-xs text-nexus-text-muted mt-1">
                Tema escuro fixo, alinhado à identidade visual do sampler.
              </p>
            </div>

            <div class="nexus-panel p-4">
              <div class="flex justify-between items-center mb-2">
                <label class="text-sm font-medium text-nexus-text">Escala da interface</label>
                <span class="text-sm font-mono text-nexus-text">{appearance.scale}</span>
              </div>
              <div class="flex items-center gap-3">
                <input type="range" min="100" max="200" step="25" bind:value={appearance.scale} class="w-full accent-nexus-accent" />
                <div class="flex gap-1">
                  {#each scales as scale}
                    <button class="w-8 h-6 rounded text-[10px] border border-nexus-border text-nexus-text-secondary bg-nexus-surface hover:bg-nexus-surface-hover"
                      class:bg-nexus-accent={appearance.scale === scale} class:text-nexus-bg={appearance.scale === scale}
                      onclick={() => (appearance.scale = scale)}
                    >
                      {scale}
                    </button>
                  {/each}
                </div>
              </div>
              <p class="text-xs text-nexus-text-muted mt-1">
                A escala é aplicada na sessão; recarregue o aplicativo para efeito em toda a interface.
              </p>
            </div>
          </div>
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .settings {
    height: 100%;
    min-height: 0;
  }
</style>
