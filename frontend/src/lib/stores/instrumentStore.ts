// ============================================================================
// instrumentStore — Estado global compartilhado (Standalone + VST3)
// ============================================================================
// Este store mantém a única fonte de verdade do instrumento ativo, usado por
// Biblioteca, Browser e Play. Nenhum dado simulado é usado em produção.
// O adaptador concreto (Tauri ou WebView2) é injetado via initInstrumentService().

import type { LibraryInfo, InstrumentInfo } from '../services/libraryService';
import type { InstrumentDefinition } from '../services/models';

// --------------------------------------------------------------------------
// Tipos de estado
// --------------------------------------------------------------------------

export interface InstrumentLoadState {
  status: 'idle' | 'loading' | 'loaded' | 'failed';
  instrumentId: string | null;
  error: string | null;
  progress: number; // 0.0 a 1.0
}

export type BrowserProvider =
  | 'samples'
  | 'sfz'
  | 'kontakt'
  | 'eastwest'
  | 'decent_sampler'
  | null;

export interface InstrumentState {
  activeInstrument: InstrumentInfo | null;
  activeDefinition: InstrumentDefinition | null;
  loadState: InstrumentLoadState;
  libraries: LibraryInfo[];
  libraryLoading: boolean;
  libraryError: string | null;
  // Navegação do Browser por provedor/format. Nenhum dado simulado.
  browserProvider: BrowserProvider;
  browserSelectedLibrary: LibraryInfo | null;
  browserLoading: boolean;
  browserError: string | null;
}

const initialState: InstrumentState = {
  activeInstrument: null,
  activeDefinition: null,
  loadState: {
    status: 'idle',
    instrumentId: null,
    error: null,
    progress: 0,
  },
  libraries: [],
  libraryLoading: false,
  libraryError: null,
  browserProvider: null,
  browserSelectedLibrary: null,
  browserLoading: false,
  browserError: null,
};

// --------------------------------------------------------------------------
// Estado reativo (Svelte 5 runes)
// --------------------------------------------------------------------------

let state: InstrumentState = { ...initialState };

export const instrumentState = {
  get activeInstrument() { return state.activeInstrument; },
  get activeDefinition() { return state.activeDefinition; },
  get loadState() { return state.loadState; },
  get libraries() { return state.libraries; },
  get libraryLoading() { return state.libraryLoading; },
  get libraryError() { return state.libraryError; },
  get isLoaded() { return state.loadState.status === 'loaded' && !!state.activeInstrument; },
  // Browser provider state
  get browserProvider() { return state.browserProvider; },
  get browserSelectedLibrary() { return state.browserSelectedLibrary; },
  get browserLoading() { return state.browserLoading; },
  get browserError() { return state.browserError; },
};

// --------------------------------------------------------------------------
// Adaptador de serviço (injetado pelo App)
// --------------------------------------------------------------------------

type LibraryService = import('../services/libraryService').LibraryService;

let service: LibraryService | null = null;

export function initInstrumentService(svc: LibraryService) {
  service = svc;
}

export function getInstrumentService(): LibraryService {
  if (!service) {
    throw new Error(
      'InstrumentService não inicializado. Chame initInstrumentService() antes de usar.'
    );
  }
  return service;
}

// --------------------------------------------------------------------------
// Mutadores internos
// --------------------------------------------------------------------------

function setActiveInstrument(inst: InstrumentInfo | null, def: InstrumentDefinition | null) {
  state = { ...state, activeInstrument: inst, activeDefinition: def };
}

function setLoadState(loadState: InstrumentLoadState) {
  state = { ...state, loadState };
}

function setLibraries(libs: LibraryInfo[]) {
  state = { ...state, libraries: libs, libraryError: null };
}

function setLibraryLoading(loading: boolean) {
  state = { ...state, libraryLoading: loading };
}

function setLibraryError(error: string | null) {
  state = { ...state, libraryError: error };
}

function setBrowserProvider(provider: BrowserProvider) {
  state = { ...state, browserProvider: provider, browserSelectedLibrary: null, browserError: null };
}

function setBrowserLoading(loading: boolean) {
  state = { ...state, browserLoading: loading };
}

function setBrowserError(error: string | null) {
  state = { ...state, browserError: error };
}

function setBrowserSelectedLibrary(lib: LibraryInfo | null) {
  state = { ...state, browserSelectedLibrary: lib };
}

// --------------------------------------------------------------------------
// Ações públicas
// --------------------------------------------------------------------------

/** Carrega a lista de bibliotecas do backend real. */
export async function loadLibraries() {
  const svc = getInstrumentService();
  setLibraryLoading(true);
  setLibraryError(null);
  try {
    const libs = await svc.listLibraries();
    setLibraries(libs);
  } catch (e) {
    setLibraryError(e instanceof Error ? e.message : 'Erro ao carregar bibliotecas');
  } finally {
    setLibraryLoading(false);
  }
}

/** Carrega um instrumento específico pela engine real. */
export async function loadInstrument(path: string) {
  const svc = getInstrumentService();
  setLoadState({ status: 'loading', instrumentId: null, error: null, progress: 0 });

  try {
    // O adaptador real chama InstrumentLoaderService.load_instrument_async
    // e retorna o InstrumentDefinition quando completado.
    const def = await svc.loadInstrumentByPath(path);
    setLoadState({ status: 'loaded', instrumentId: path, error: null, progress: 1.0 });

    // Montar InstrumentInfo a partir da definition real
    const info: InstrumentInfo = {
      id: path,
      name: def.name,
      format: def.category ?? 'Desconhecido',
      libraryId: '',
      libraryName: '',
      filePath: path,
      articulationNames: def.articulations.map((a) => a.name),
    };
    setActiveInstrument(info, def);
  } catch (e) {
    setLoadState({
      status: 'failed',
      instrumentId: null,
      error: e instanceof Error ? e.message : 'Falha ao carregar instrumento',
      progress: 0,
    });
    throw e;
  }
}

/** Descarga o instrumento ativo. */
export async function unloadInstrument() {
  setActiveInstrument(null, null);
  setLoadState({ status: 'idle', instrumentId: null, error: null, progress: 0 });
}

/** Retorna a definição atual do instrumento (para uso no Play). */
export function getActiveDefinition(): InstrumentDefinition | null {
  return state.activeDefinition;
}

/** Retorna o InstrumentInfo atual. */
export function getActiveInstrument(): InstrumentInfo | null {
  return state.activeInstrument;
}

/** Seleciona um provedor no Browser. Corrige o problema de navegação presa em SFZ. */
export function selectBrowserProvider(provider: BrowserProvider) {
  setBrowserProvider(provider);
}

/** Seleciona uma biblioteca no contexto do Browser. */
export function selectBrowserLibrary(lib: LibraryInfo | null) {
  setBrowserSelectedLibrary(lib);
}

/** Verifica se um provedor está selecionado. */
export function isBrowserProvider(provider: BrowserProvider) {
  return state.browserProvider === provider;
}
