// ============================================================================
// LibraryService — Interface compartilhada (Standalone Tauri + VST3 WebView2)
// ============================================================================
// Esta interface define o contrato de comunicação com o backend Rust.
// Os adaptadores concretos (TauriAdapter, WebView2Adapter) implementam
// esta interface sem que os componentes Svelte conheçam detalhes de IPC.

import type { Library, BrowserInstrument, Creator, Category } from './models';

export interface LibraryInfo {
  id: string;
  name: string;
  creator: string;
  format: string;
  instrumentCount: number;
  coverPath: string | null;
  coverUrl: string | null;
  indexed: boolean;
  status: 'installed' | 'indexing' | 'error' | 'unavailable';
}

export interface InstrumentInfo {
  id: string;
  name: string;
  format: string;
  libraryId: string;
  libraryName: string;
  filePath: string;
  articulationNames: string[];
}

export interface LibraryFilters {
  search: string;
  format: string | null;
  creator: string | null;
  sort: 'name' | 'format' | 'count';
  sortDir: 'asc' | 'desc';
}

export interface LibraryService {
  // Comandos discretos (via IPC)
  listLibraries(): Promise<LibraryInfo[]>;
  getLibrary(id: string): Promise<LibraryInfo | null>;
  listInstruments(libraryId: string): Promise<InstrumentInfo[]>;
  getInstrument(id: string): Promise<InstrumentInfo | null>;
  addLibraryDirectory(path: string): Promise<void>;
  removeLibrary(id: string): Promise<void>;
  rescanLibrary(id: string): Promise<void>;
  searchInstruments(query: string): Promise<InstrumentInfo[]>;

  // Capas
  getCoverUrl(libraryId: string): Promise<string | null>;
  refreshCovers(): Promise<void>;

  // Estado
  isLoading(): boolean;
  getError(): string | null;
}

// ============================================================================
// Adaptador base (não implementado — será preenchido por Tauri/WebView2)
// ============================================================================

export class LibraryServiceError extends Error {
  constructor(message: string, public readonly code: string = 'LIBRARY_ERROR') {
    super(message);
    this.name = 'LibraryServiceError';
  }
}

export function createLibraryService(): LibraryService {
  throw new LibraryServiceError(
    'LibraryService não inicializado. Use TauriLibraryServiceAdapter ou WebView2LibraryServiceAdapter.'
  );
}
