// ============================================================================
// LibraryService — Interface compartilhada (Standalone Tauri + VST3 WebView2)
// ============================================================================
// Esta interface define o contrato de comunicação com o backend Rust.
// Os adaptadores concretos (TauriAdapter, WebView2Adapter) implementam
// esta interface sem que os componentes Svelte conheçam detalhes de IPC.

import type { Library, BrowserInstrument, Creator, Category } from './models';

export interface ArticulationDefinitionRef {
  name: string;
  articulation_type?: string;
  keyswitch_note?: number | null;
  cc_number?: number | null;
  cc_value?: number | null;
}

export interface InstrumentDefinition {
  name: string;
  author: string | null;
  vendor: string | null;
  category: string | null;
  product_id: string | null;
  zones: Array<{
    name: string | null;
    lokey: number;
    hikey: number;
    lovel: number;
    hivel: number;
    pitch_keycenter: number;
    sample_path: string;
    sample_offset_frames: number;
    sample_length_frames: number | null;
    loop_start: number | null;
    loop_end: number | null;
    articulation: string | null;
    round_robin_group: string | null;
    keyswitch_note: number | null;
  }>;
  articulations: ArticulationDefinitionRef[];
  cc_mappings: Array<{
    cc_number: number;
    parameter_name: string;
    min_value: number;
    max_value: number;
  }>;
  playback_params: {
    polyphony: number;
    glide_secs: number;
    glide_enabled: boolean;
    unison_voices: number;
    unison_detune: number;
    pan: number;
    volume: number;
    transpose: number;
    tune: number;
  };
}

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

  // Carregamento de instrumento (definição completa para o engine)
  loadInstrumentByPath(path: string): Promise<InstrumentDefinition>;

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
