// ============================================================================
// tauriAdapter — Adaptador LibraryService para Standalone (Tauri 2)
// ============================================================================
//
// Usa Tauri `invoke` para chamar comandos Rust no backend.
// Zero IPC na thread de áudio: todos os comandos são discretos (carregar
// instrumento, listar bibliotecas, capas, configurações).
//
// A camada de transporte (invoke + associação requestId/Promise/timeout)
// é centralizada em src/services/nexusBridge.ts; este adaptador apenas
// traduz a interface LibraryService para os comandos Tauri registrados em
// crates/nexus-tauri-app/src/main.rs.
// ============================================================================

import type { LibraryInfo, InstrumentInfo } from './libraryService';
import { LibraryServiceError } from './libraryService';
import { nexusBridge } from '../services/nexusBridge';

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

  private async request<T = unknown>(
    command: string,
    payload: Record<string, unknown> = {},
  ): Promise<T> {
    this.loading = true;
    this.error = null;
    try {
      const response = await nexusBridge.send<Record<string, unknown>>(command, payload, {
        timeout: 30000,
      });
      if (!response.success) {
        throw new Error(response.error ?? `Falha no comando '${command}'`);
      }
      return response.data as T;
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro desconhecido';
      throw new LibraryServiceError(this.error);
    } finally {
      this.loading = false;
    }
  }

  async listLibraries(): Promise<LibraryInfo[]> {
    const result = await this.request<{ libraries: LibraryInfo[] }>('nexus_list_libraries');
    return result.libraries ?? [];
  }

  async getLibrary(id: string): Promise<LibraryInfo | null> {
    const result = await this.request<{ library: LibraryInfo | null }>('nexus_get_library', { id });
    return result.library ?? null;
  }

  async listInstruments(libraryId: string): Promise<InstrumentInfo[]> {
    const result = await this.request<{ instruments: InstrumentInfo[] }>('nexus_list_instruments', {
      library_id: libraryId,
    });
    return result.instruments ?? [];
  }

  async getInstrument(id: string): Promise<InstrumentInfo | null> {
    const result = await this.request<{ instrument: InstrumentInfo | null }>('nexus_get_instrument', {
      id,
    });
    return result.instrument ?? null;
  }

  /** Carrega um instrumento pelo caminho do arquivo. Retorna a definition real. */
  async loadInstrumentByPath(path: string): Promise<InstrumentDefRaw> {
    return this.request<{ definition: InstrumentDefRaw }>('nexus_load_instrument_by_path', {
      path,
    }).then((r) => r.definition);
  }

  async addLibraryDirectory(path: string): Promise<void> {
    await this.request<void>('nexus_add_library_directory', { path });
  }

  async removeLibrary(id: string): Promise<void> {
    await this.request<void>('nexus_remove_library', { id });
  }

  async rescanLibrary(id: string): Promise<void> {
    await this.request<void>('nexus_rescan_library', { id });
  }

  async searchInstruments(query: string): Promise<InstrumentInfo[]> {
    const result = await this.request<{ instruments: InstrumentInfo[] }>('nexus_search_instruments', {
      query,
    });
    return result.instruments ?? [];
  }

  async getCoverUrl(libraryId: string): Promise<string | null> {
    try {
      const result = await this.request<{ coverUrl: string | null }>('nexus_get_cover_url', {
        library_id: libraryId,
      });
      return result.coverUrl ?? null;
    } catch {
      // Capa ausente não é erro crítico
      return null;
    }
  }

  async refreshCovers(): Promise<void> {
    await this.request<void>('nexus_refresh_covers');
  }

  isLoading(): boolean {
    return this.loading;
  }

  getError(): string | null {
    return this.error;
  }

  /** Estado do transporte Tauri. */
  getTransport(): 'tauri' | 'none' {
    return nexusBridge.getTransport() === 'tauri' ? 'tauri' : 'none';
  }
}

export function createTauriLibraryService() {
  return new TauriLibraryServiceAdapter();
}

export function isTauriEnvironment(): boolean {
  return typeof window !== 'undefined' && !!(window as any).__TAURI__ && nexusBridge.isConnected();
}
