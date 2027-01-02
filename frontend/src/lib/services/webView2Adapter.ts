// ============================================================================
// webView2Adapter — Adaptador LibraryService para VST3 (WebView2)
// ============================================================================
//
// Comunica com o engine Rust hospedado no plugin VST3 via WebView2
// postMessage (JS -> Rust) e evento 'message' (Rust -> JS).
// Zero IPC na thread de áudio: comandos discretos via postMessage.
//
// Protocolo respeitado exatamente conforme o dispatcher Rust
// (crates/nexus-webview-host/src/lib.rs):
//
//   Requisição JS:   { "type": "<comando>", "requestId": "<id>", "params": <args> }
//   Resposta ok:     { "requestId": "<id>", "<chave_dados>: <valor> }
//   Resposta erro:   { "requestId": "<id>", "error": "<msg>", "type": "<comando>_error" }
//
// A camada de transporte (postMessage + associação requestId/Promise/timeout)
// é centralizada em src/services/nexusBridge.ts.
// ============================================================================

import type { LibraryInfo, InstrumentInfo } from './libraryService';
import { LibraryServiceError } from './libraryService';
import { nexusBridge, type NexusResponse } from '../services/nexusBridge';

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

export class WebView2LibraryServiceAdapter {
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
    const result = await this.request<{ library: LibraryInfo | null }>('nexus_get_library', {
      id,
    });
    return result.library ?? null;
  }

  async listInstruments(libraryId: string): Promise<InstrumentInfo[]> {
    const result = await this.request<{ instruments: InstrumentInfo[] }>(
      'nexus_list_instruments',
      { library_id: libraryId },
    );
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

  /** Estado do transporte WebView2 (útil para depuração de ambiente VST3). */
  getTransport(): 'webview2' | 'none' {
    return nexusBridge.getTransport() === 'webview2' ? 'webview2' : 'none';
  }

  /** Escuta eventos não solicitados do backend (ex.: telemetria). */
  onEvent(type: string, listener: (data: unknown) => void): void {
    nexusBridge.on(type, listener);
  }

  offEvent(type: string, listener: (data: unknown) => void): void {
    nexusBridge.off(type, listener);
  }
}

export function createWebView2LibraryService() {
  return new WebView2LibraryServiceAdapter();
}

// Verifica se o ambiente WebView2 está disponível antes de criar o adaptador.
export function isWebView2Environment(): boolean {
  return typeof window !== 'undefined' && !!window.chrome?.webview && nexusBridge.isConnected();
}
