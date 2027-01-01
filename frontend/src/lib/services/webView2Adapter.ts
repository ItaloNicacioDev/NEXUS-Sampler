// ============================================================================
// webView2Adapter — Adaptador LibraryService para VST3 (WebView2)
// ============================================================================
// Comunica com o engine Rust hospedado no plugin VST3 via WebView2
// postMessage (JS -> Rust) e evento 'message' (Rust -> JS).
// Zero IPC na thread de áudio: comandos discretos via postMessage,
// parâmetros via atomics (gerenciados pelo lado Rust).

import type { LibraryInfo, InstrumentInfo, LibraryFilters } from './libraryService';
import { LibraryServiceError } from './libraryService';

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
// Tipos de mensagem
// --------------------------------------------------------------------------

type WebViewMessage = {
  type: string;
  requestId?: string;
  [key: string]: unknown;
};

type PendingRequest = {
  resolve: (value: unknown) => void;
  reject: (error: Error) => void;
};

// --------------------------------------------------------------------------
// Implementação
// --------------------------------------------------------------------------

export class WebView2LibraryServiceAdapter {
  private pendingRequests = new Map<string, PendingRequest>();
  private loading = false;
  private error: string | null = null;
  private requestCounter = 0;

  private nextRequestId(): string {
    this.requestCounter += 1;
    return `req_${Date.now()}_${this.requestCounter}`;
  }

  private post(type: string, payload: Record<string, unknown> = {}) {
    if (!window.chrome || !window.chrome.webview) {
      throw new LibraryServiceError(
        'WebView2 não disponível. O frontend deve estar rodando dentro de um editor VST3.'
      );
    }
    window.chrome.webview.postMessage(JSON.stringify({ type, ...payload }));
  }

  private handleMessage(event: MessageEvent) {
    let data: WebViewMessage;
    try {
      data = typeof event.data === 'string' ? JSON.parse(event.data) : event.data;
    } catch {
      return; // ignora mensagens inválidas
    }

    const { type, requestId, ...rest } = data;

    // Resposta a uma requisição pendente
    if (requestId && this.pendingRequests.has(requestId)) {
      const pending = this.pendingRequests.get(requestId)!;
      this.pendingRequests.delete(requestId);

      if (type.endsWith('_error') || data.error) {
        pending.reject(new Error((data.error as string) || 'Erro desconhecido'));
      } else {
        pending.resolve(rest);
      }
      return;
    }

    // Eventos não solicitados (telemetria, etc.) podem ser tratados aqui
    // no futuro sem quebrar o request/response.
  }

  private async request<T = unknown>(
    type: string,
    payload: Record<string, unknown> = {}
  ): Promise<T> {
    return new Promise((resolve, reject) => {
      const requestId = this.nextRequestId();
      this.pendingRequests.set(requestId, { resolve: resolve as (v: unknown) => void, reject });
      this.post(type, { requestId, ...payload });
    });
  }

  constructor() {
    if (window.chrome && window.chrome.webview) {
      window.chrome.webview.addEventListener('message', (e) => this.handleMessage(e));
    }
  }

  async listLibraries(): Promise<LibraryInfo[]> {
    this.loading = true;
    this.error = null;
    try {
      const result = await request<{ libraries: LibraryInfo[] }>('nexus_list_libraries');
      return result.libraries ?? [];
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro ao listar bibliotecas';
      throw new LibraryServiceError(this.error);
    } finally {
      this.loading = false;
    }
  }

  async getLibrary(id: string): Promise<LibraryInfo | null> {
    try {
      const result = await request<{ library: LibraryInfo | null }>('nexus_get_library', { id });
      return result.library ?? null;
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro ao obter biblioteca';
      throw new LibraryServiceError(this.error);
    }
  }

  async listInstruments(libraryId: string): Promise<InstrumentInfo[]> {
    try {
      const result = await request<{ instruments: InstrumentInfo[] }>(
        'nexus_list_instruments',
        { libraryId }
      );
      return result.instruments ?? [];
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro ao listar instrumentos';
      throw new LibraryServiceError(this.error);
    }
  }

  async getInstrument(id: string): Promise<InstrumentInfo | null> {
    try {
      const result = await request<{ instrument: InstrumentInfo | null }>(
        'nexus_get_instrument',
        { id }
      );
      return result.instrument ?? null;
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro ao obter instrumento';
      throw new LibraryServiceError(this.error);
    }
  }

  async loadInstrumentByPath(path: string): Promise<InstrumentDefRaw> {
    this.loading = true;
    this.error = null;
    try {
      const result = await request<{ definition: InstrumentDefRaw }>(
        'nexus_load_instrument_by_path',
        { path }
      );
      return result.definition;
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Falha ao carregar instrumento';
      throw new LibraryServiceError(this.error);
    } finally {
      this.loading = false;
    }
  }

  async addLibraryDirectory(path: string): Promise<void> {
    try {
      await request<void>('nexus_add_library_directory', { path });
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro ao adicionar biblioteca';
      throw new LibraryServiceError(this.error);
    }
  }

  async removeLibrary(id: string): Promise<void> {
    try {
      await request<void>('nexus_remove_library', { id });
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro ao remover biblioteca';
      throw new LibraryServiceError(this.error);
    }
  }

  async rescanLibrary(id: string): Promise<void> {
    try {
      await request<void>('nexus_rescan_library', { id });
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro ao reescanear biblioteca';
      throw new LibraryServiceError(this.error);
    }
  }

  async searchInstruments(query: string): Promise<InstrumentInfo[]> {
    try {
      const result = await request<{ instruments: InstrumentInfo[] }>(
        'nexus_search_instruments',
        { query }
      );
      return result.instruments ?? [];
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Erro na pesquisa';
      throw new LibraryServiceError(this.error);
    }
  }

  async getCoverUrl(libraryId: string): Promise<string | null> {
    try {
      const result = await request<{ coverUrl: string | null }>('nexus_get_cover_url', {
        libraryId,
      });
      return result.coverUrl ?? null;
    } catch {
      return null;
    }
  }

  async refreshCovers(): Promise<void> {
    try {
      await request<void>('nexus_refresh_covers');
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

export function createWebView2LibraryService() {
  return new WebView2LibraryServiceAdapter();
}
