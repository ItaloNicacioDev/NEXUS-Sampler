// ============================================================================
// libraryStore — Camada de Biblioteca sobre o estado global compartilhado
// ============================================================================
// Este store expõe ações específicas da Biblioteca (pesquisa, filtros,
// ordenação) delegando o estado real para instrumentStore.ts, que é a
// única fonte de verdade compartilhada por Biblioteca, Browser e Play.

import type { LibraryFilters } from '../services/libraryService';
import {
  instrumentState,
  initInstrumentService,
  getInstrumentService,
  loadLibraries as loadLibrariesAction,
  unloadInstrument,
} from './instrumentStore';

export { getActiveInstrument, getActiveDefinition } from './instrumentStore';
import { LibraryServiceError } from '../services/libraryService';

type LibraryInfo = import('../services/libraryService').LibraryInfo;
type InstrumentInfo = import('../services/libraryService').InstrumentInfo;

// --------------------------------------------------------------------------
// Estado reativo derivado do instrumentState (fonte única de verdade)
// --------------------------------------------------------------------------

// Biblioteca selecionada (estado local da aba Biblioteca)
let selectedLibrary: LibraryInfo | null = null;

export const libraryState = {
  get libraries() { return instrumentState.libraries; },
  get activeInstrument() { return instrumentState.activeInstrument; },
  get activeDefinition() { return instrumentState.activeDefinition; },
  get loadState() { return instrumentState.loadState; },
  get libraryLoading() { return instrumentState.libraryLoading; },
  get libraryError() { return instrumentState.libraryError; },
  get isLoaded() { return instrumentState.isLoaded; },
  get selectedLibrary() { return selectedLibrary; },
  set selectedLibrary(lib: LibraryInfo | null) { selectedLibrary = lib; },
  get filters() { return { ...filters }; },
};

// --------------------------------------------------------------------------
// Filtros locais (apenas apresentação da Biblioteca)
// --------------------------------------------------------------------------

let filters: LibraryFilters = {
  search: '',
  format: null,
  creator: null,
  sort: 'name',
  sortDir: 'asc',
};

export function getFilters(): LibraryFilters {
  return { ...filters };
}

export function setFilters(updates: Partial<LibraryFilters>) {
  filters = { ...filters, ...updates };
}

// --------------------------------------------------------------------------
// Bibliotecas filtradas (derivadas)
// --------------------------------------------------------------------------

export function getFilteredLibraries(): LibraryInfo[] {
  let result = [...instrumentState.libraries];

  if (filters.search) {
    const q = filters.search.toLowerCase();
    result = result.filter(
      (l) =>
        l.name.toLowerCase().includes(q) || l.creator.toLowerCase().includes(q)
    );
  }

  if (filters.format) {
    result = result.filter((l) => l.format === filters.format);
  }

  if (filters.creator) {
    result = result.filter((l) => l.creator === filters.creator);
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

// --------------------------------------------------------------------------
// Inicialização do serviço
// --------------------------------------------------------------------------

export function initLibraryService(svc: import('../services/libraryService').LibraryService) {
  initInstrumentService(svc);
}

export function getLibraryService(): import('../services/libraryService').LibraryService {
  return getInstrumentService();
}

// --------------------------------------------------------------------------
// Ações
// --------------------------------------------------------------------------

export async function loadLibraries() {
  await loadLibrariesAction();
}

export async function loadLibraryDetail(id: string) {
  // No fluxo de sampler, selecionar uma biblioteca mostra seus instrumentos.
  // O carregamento real do instrumento é feito por loadInstrument().
  const svc = getLibraryService();
  const lib = await svc.getLibrary(id);
  if (!lib) {
    throw new LibraryServiceError('Biblioteca não encontrada');
  }
  // A Biblioteca não carrega automaticamente o primeiro instrumento;
  // o usuário escolhe via InstrumentCard (duplo clique).
  return lib;
}

export async function unloadActiveInstrument() {
  await unloadInstrument();
}

export async function addLibraryDir(path: string) {
  const svc = getLibraryService();
  await svc.addLibraryDirectory(path);
  await loadLibraries();
}

export async function removeLibrary(id: string) {
  const svc = getLibraryService();
  await svc.removeLibrary(id);
  await loadLibraries();
}

export async function searchInstruments(query: string) {
  const svc = getLibraryService();
  const results = await svc.searchInstruments(query);
  return results;
}

export async function refreshCovers() {
  const svc = getLibraryService();
  await svc.refreshCovers();
  await loadLibraries();
}

// Re-exportar loadInstrument do instrumentStore para conveniência
export async function loadInstrument(path: string) {
  const svc = getInstrumentService();
  return svc.loadInstrumentByPath(path);
}
