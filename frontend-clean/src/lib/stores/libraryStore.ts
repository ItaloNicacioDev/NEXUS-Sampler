// ============================================================================
// libraryStore — Estado reativo da Biblioteca (Svelte 5 runes)
// ============================================================================
// Usa $state para estado reativo. Os componentes consomem este store
// e não precisam saber como os dados são carregados (adaptador de serviço).

import type { LibraryInfo, InstrumentInfo, LibraryFilters, LibraryService } from '../services/libraryService';
import { createLibraryService, LibraryServiceError } from '../services/libraryService';

interface LibraryState {
  libraries: LibraryInfo[];
  instruments: InstrumentInfo[];
  selectedLibrary: LibraryInfo | null;
  selectedInstrument: InstrumentInfo | null;
  filters: LibraryFilters;
  loading: boolean;
  error: string | null;
  view: 'libraries' | 'instruments'; // 'libraries' = grade de bibliotecas, 'instruments' = instrumentos de uma biblioteca
}

const initialState: LibraryState = {
  libraries: [],
  instruments: [],
  selectedLibrary: null,
  selectedInstrument: null,
  filters: {
    search: '',
    format: null,
    creator: null,
    sort: 'name',
    sortDir: 'asc',
  },
  loading: false,
  error: null,
  view: 'libraries',
};

let state: LibraryState = { ...initialState };
let service: LibraryService | null = null;

export function initLibraryService(svc: LibraryService) {
  service = svc;
}

export function getLibraryService(): LibraryService {
  if (!service) {
    throw new LibraryServiceError(
      'LibraryService não inicializado. Chame initLibraryService() antes de usar a biblioteca.'
    );
  }
  return service;
}

export const libraryState = {
  get libraries() { return state.libraries; },
  get instruments() { return state.instruments; },
  get selectedLibrary() { return state.selectedLibrary; },
  get selectedInstrument() { return state.selectedInstrument; },
  get filters() { return state.filters; },
  get loading() { return state.loading; },
  get error() { return state.error; },
  get view() { return state.view; },
  get filteredLibraries() {
    return filterLibraries(state.libraries, state.filters);
  },
};

function filterLibraries(libs: LibraryInfo[], filters: LibraryFilters): LibraryInfo[] {
  let result = [...libs];

  if (filters.search) {
    const q = filters.search.toLowerCase();
    result = result.filter(l => l.name.toLowerCase().includes(q) || l.creator.toLowerCase().includes(q));
  }

  if (filters.format) {
    result = result.filter(l => l.format === filters.format);
  }

  if (filters.creator) {
    result = result.filter(l => l.creator === filters.creator);
  }

  result.sort((a, b) => {
    let cmp = 0;
    if (filters.sort === 'name') {
      cmp = a.name.localeCompare(b.name);
    } else if (filters.sort === 'format') {
      cmp = a.format.localeCompare(b.format);
    } else if (filters.sort === 'count') {
      cmp = a.instrumentCount - b.instrumentCount;
    }
    return filters.sortDir === 'desc' ? -cmp : cmp;
  });

  return result;
}

export function setFilters(updates: Partial<LibraryFilters>) {
  state = { ...state, filters: { ...state.filters, ...updates } };
}

export function setView(view: 'libraries' | 'instruments') {
  state = { ...state, view };
}

export function goBack() {
  state = { ...state, view: 'libraries', selectedLibrary: null, instruments: [] };
}

export function setSelectedLibrary(lib: LibraryInfo | null) {
  state = { ...state, selectedLibrary: lib };
}

export function setSelectedInstrument(inst: InstrumentInfo | null) {
  state = { ...state, selectedInstrument: inst };
}

export function setLoading(loading: boolean) {
  state = { ...state, loading };
}

export function setError(error: string | null) {
  state = { ...state, error };
}

export function setLibraries(libs: LibraryInfo[]) {
  state = { ...state, libraries: libs, error: null };
}

export function setInstruments(insts: InstrumentInfo[]) {
  state = { ...state, instruments: insts, error: null };
}

// ============================================================================
// Ações assíncronas (delegam ao service adapter)
// ============================================================================

export async function loadLibraries() {
  if (!service) throw new LibraryServiceError('Service não inicializado');
  setLoading(true);
  setError(null);
  try {
    const libs = await service.listLibraries();
    setLibraries(libs);
    setView('libraries');
  } catch (e) {
    setError(e instanceof Error ? e.message : 'Erro ao carregar bibliotecas');
  } finally {
    setLoading(false);
  }
}

export async function loadLibraryDetail(id: string) {
  if (!service) throw new LibraryServiceError('Service não inicializado');
  setLoading(true);
  setError(null);
  try {
    const lib = await service.getLibrary(id);
    if (lib) {
      setSelectedLibrary(lib);
      const insts = await service.listInstruments(id);
      setInstruments(insts);
      setView('instruments');
    } else {
      setError('Biblioteca não encontrada');
    }
  } catch (e) {
    setError(e instanceof Error ? e.message : 'Erro ao carregar biblioteca');
  } finally {
    setLoading(false);
  }
}

export async function loadInstrumentDetail(id: string) {
  if (!service) throw new LibraryServiceError('Service não inicializado');
  setLoading(true);
  setError(null);
  try {
    const inst = await service.getInstrument(id);
    if (inst) {
      setSelectedInstrument(inst);
      // Notificar via callback (tratado pelo App)
    } else {
      setError('Instrumento não encontrado');
    }
  } catch (e) {
    setError(e instanceof Error ? e.message : 'Erro ao carregar instrumento');
  } finally {
    setLoading(false);
  }
}

export async function addLibraryDir(path: string) {
  if (!service) throw new LibraryServiceError('Service não inicializado');
  setLoading(true);
  setError(null);
  try {
    await service.addLibraryDirectory(path);
    await loadLibraries();
  } catch (e) {
    setError(e instanceof Error ? e.message : 'Erro ao adicionar biblioteca');
  } finally {
    setLoading(false);
  }
}

export async function removeLibrary(id: string) {
  if (!service) throw new LibraryServiceError('Service não inicializado');
  setLoading(true);
  setError(null);
  try {
    await service.removeLibrary(id);
    await loadLibraries();
    if (state.selectedLibrary?.id === id) {
      setSelectedLibrary(null);
      setInstruments([]);
      setView('libraries');
    }
  } catch (e) {
    setError(e instanceof Error ? e.message : 'Erro ao remover biblioteca');
  } finally {
    setLoading(false);
  }
}

export async function searchInstruments(query: string) {
  if (!service) throw new LibraryServiceError('Service não inicializado');
  setLoading(true);
  setError(null);
  try {
    const results = await service.searchInstruments(query);
    setInstruments(results);
    setSelectedLibrary(null);
    setView('instruments');
  } catch (e) {
    setError(e instanceof Error ? e.message : 'Erro na pesquisa');
  } finally {
    setLoading(false);
  }
}

export async function refreshCovers() {
  if (!service) throw new LibraryServiceError('Service não inicializado');
  try {
    await service.refreshCovers();
    await loadLibraries();
  } catch (e) {
    setError(e instanceof Error ? e.message : 'Erro ao atualizar capas');
  }
}
