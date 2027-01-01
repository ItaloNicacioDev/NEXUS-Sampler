// ============================================================================
// tauriAdapter — Adaptador LibraryService para Standalone (Tauri 2)
// ============================================================================
// Usa Tauri `invoke` para chamar comandos Rust no backend.
// Zero IPC na thread de áudio: todos os comandos são discretos (carregar
// instrumento, listar bibliotecas, capas, configurações).

import type { LibraryInfo, InstrumentInfo, LibraryFilters } from './libraryService';
import { LibraryServiceError } from './libraryService';
import { invoke } from '@tauri-apps/api/core';

type InstrumentDefRaw = {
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
  articulations: Array<{
    name: string;
    articulation_type: string;
    keyswitch_note: number | null;
    cc_number: number | null;
    cc_value: number | null;
  }>;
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
};

// --------------------------------------------------------------------------
// Implementação
// --------------------------------------------------------------------------

export class TauriLibraryServiceAdapter {
  private loading = false;
  private error: string | null = null;

  async listLibraries(): Promise<LibraryInfo[]> {
    this.loading = true;
    this.error = null;
    try {
      const libs = await invoke<LibraryInfo[]>('nexus_list_libraries');
      return libs;
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro ao listar bibliotecas';
      throw new LibraryServiceError(this.error);
    } finally {
      this.loading = false;
    }
  }

  async getLibrary(id: string): Promise<LibraryInfo | null> {
    try {
      return await invoke<LibraryInfo | null>('nexus_get_library', { id });
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro ao obter biblioteca';
      throw new LibraryServiceError(this.error);
    }
  }

  async listInstruments(libraryId: string): Promise<InstrumentInfo[]> {
    try {
      return await invoke<InstrumentInfo[]>('nexus_list_instruments', { libraryId });
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro ao listar instrumentos';
      throw new LibraryServiceError(this.error);
    }
  }

  async getInstrument(id: string): Promise<InstrumentInfo | null> {
    try {
      return await invoke<InstrumentInfo | null>('nexus_get_instrument', { id });
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro ao obter instrumento';
      throw new LibraryServiceError(this.error);
    }
  }

  /** Carrega um instrumento pelo caminho do arquivo. Retorna a definition real. */
  async loadInstrumentByPath(path: string): Promise<InstrumentDefRaw> {
    this.loading = true;
    this.error = null;
    try {
      return await invoke<InstrumentDefRaw>('nexus_load_instrument_by_path', { path });
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Falha ao carregar instrumento';
      throw new LibraryServiceError(this.error);
    } finally {
      this.loading = false;
    }
  }

  async addLibraryDirectory(path: string): Promise<void> {
    try {
      await invoke<void>('nexus_add_library_directory', { path });
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro ao adicionar biblioteca';
      throw new LibraryServiceError(this.error);
    }
  }

  async removeLibrary(id: string): Promise<void> {
    try {
      await invoke<void>('nexus_remove_library', { id });
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro ao remover biblioteca';
      throw new LibraryServiceError(this.error);
    }
  }

  async rescanLibrary(id: string): Promise<void> {
    try {
      await invoke<void>('nexus_rescan_library', { id });
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro ao reescanear biblioteca';
      throw new LibraryServiceError(this.error);
    }
  }

  async searchInstruments(query: string): Promise<InstrumentInfo[]> {
    try {
      return await invoke<InstrumentInfo[]>('nexus_search_instruments', { query });
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro na pesquisa';
      throw new LibraryServiceError(this.error);
    }
  }

  async getCoverUrl(libraryId: string): Promise<string | null> {
    try {
      return await invoke<string | null>('nexus_get_cover_url', { libraryId });
    } catch (e) {
      // Capa ausente não é erro crítico
      return null;
    }
  }

  async refreshCovers(): Promise<void> {
    try {
      await invoke<void>('nexus_refresh_covers');
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro ao atualizar capas';
      throw new LibraryServiceError(this.error);
    }
  }

  isLoading(): boolean {
    return this.loading;
  }

  getError(): string | null {
    return this.error;
  }
}

export function createTauriLibraryService() {
  return new TauriLibraryServiceAdapter();
}
