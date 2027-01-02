// ============================================================================
// nexusBridge — Ponte centralizada de comunicação Frontend <-> Rust (Standalone + VST3)
// ============================================================================
//
// Implementa o protocolo de comando discreto do engine Rust, idêntico para
// os dois ambientes de hospedagem do mesmo frontend Svelte:
//
//   Standalone (Tauri 2):   comandos via `invoke` (tauri::command).
//   VST3 (WebView2):        comandos via `postMessage` { type, requestId, params }
//                           e respostas via evento 'message' do WebView2.
//
// Nenhum comando é inventado aqui: a lista de comandos espelha exatamente os
// handlers Rust registrados em crates/nexus-tauri-app/src/main.rs e
// crates/nexus-webview-host/src/lib.rs.
//
// Protocolo de resposta WebView2 (build_webview_response):
//   Sucesso:  { "requestId": "<id>", "<chave_dados>: <valor> }
//   Erro:     { "requestId": "<id>", "error": "<msg>", "type": "<comando>_error" }
//

import { invoke } from '@tauri-apps/api/core';

export interface NexusRequest {
  requestId: string;
  command: string;
  payload?: unknown;
}

export interface NexusResponse<T = unknown> {
  requestId: string;
  success: boolean;
  data?: T;
  error?: string;
}

export type NexusTransport = 'tauri' | 'webview2' | 'none';

export interface NexusBridgeOptions {
  /** Timeout padrão das requisições, em ms. */
  timeout?: number;
}

type Pending = {
  resolve: (value: unknown) => void;
  reject: (reason?: unknown) => void;
  timer?: ReturnType<typeof setTimeout>;
};

type Listener = (data: unknown) => void;

/** Resposta de comando Tauri (CommandResponse<T> registrada no Rust). */
type TauriCommandResponse<T = unknown> = {
  ok: boolean;
  data?: T;
  error?: string;
};

/** Detecta o ambiente de hospedagem disponível. */
function detectTransport(): NexusTransport {
  if (typeof window !== 'undefined' && !!(window as any).chrome?.webview) {
    return 'webview2';
  }
  if (typeof window !== 'undefined' && !!(window as any).__TAURI__) {
    return 'tauri';
  }
  return 'none';
}

function generateRequestId(): string {
  return `req_${Date.now()}_${Math.random().toString(36).slice(2, 10)}`;
}

// --------------------------------------------------------------------------
// Implementação
// --------------------------------------------------------------------------

export class NexusBridge {
  private readonly transport: NexusTransport;
  private readonly timeout: number;
  private readonly pending = new Map<string, Pending>();
  private readonly listeners = new Map<string, Set<Listener>>();
  private connected = false;

  constructor(options: NexusBridgeOptions = {}) {
    this.transport = detectTransport();
    this.timeout = options.timeout ?? 10000;

    if (this.transport === 'webview2') {
      this.setupWebView2();
      this.connected = true;
    } else if (this.transport === 'tauri') {
      this.connected = true;
    }

    this.emit('transport:detected', { transport: this.transport });
    this.emit('connected', { transport: this.transport, connected: this.connected });
  }

  // ------------------------------------------------------------------
  // Estado da conexão
  // ------------------------------------------------------------------

  getTransport(): NexusTransport {
    return this.transport;
  }

  isConnected(): boolean {
    return this.connected;
  }

  /**
   * Assina eventos. Eventos: 'connected', 'disconnected',
   * 'transport:detected' e qualquer evento não solicitado vindo do backend
   * (ex.: 'telemetry'). Use '*' para escutar todos os eventos.
   */
  on(event: string, listener: Listener): void {
    let set = this.listeners.get(event);
    if (!set) {
      set = new Set();
      this.listeners.set(event, set);
    }
    set.add(listener);
  }

  off(event: string, listener: Listener): void {
    this.listeners.get(event)?.delete(listener);
  }

  private emit(event: string, data: unknown): void {
    this.listeners.get(event)?.forEach((fn) => fn(data));
    this.listeners.get('*')?.forEach((fn) => fn({ event, data }));
  }

  // ------------------------------------------------------------------
  // Envio de comando
  // ------------------------------------------------------------------

  /**
   * Envia um comando ao backend Rust e retorna uma Promise resolvida com
   * a resposta padronizada NexusResponse. A associação requestId/response
   * é feita internamente; timeouts rejeitam a Promise.
   */
  async send<T = unknown>(
    command: string,
    payload?: unknown,
    opts?: { timeout?: number; signal?: AbortSignal },
  ): Promise<NexusResponse<T>> {
    if (!this.connected) {
      return Promise.reject<NexusResponse<T>>(
        new Error(
          `NexusBridge: ambiente de hospedagem não disponível (transport=${this.transport}).`,
        ),
      );
    }

    const requestId = generateRequestId();
    const timeoutMs = opts?.timeout ?? this.timeout;

    return new Promise<NexusResponse<T>>((resolve, reject) => {
      const settle = (value: NexusResponse<T>) => {
        if (pending.timer) clearTimeout(pending.timer);
        this.pending.delete(requestId);
        resolve(value);
      };

      const pending: Pending = {
        resolve: (v) => settle(v as NexusResponse<T>),
        reject: (reason) => {
          if (pending.timer) clearTimeout(pending.timer);
          this.pending.delete(requestId);
          reject(reason);
        },
      };

      if (timeoutMs > 0) {
        pending.timer = setTimeout(() => {
          this.pending.delete(requestId);
          reject(
            new Error(
              `NexusBridge: timeout de ${timeoutMs}ms aguardando resposta do comando '${command}'.`,
            ),
          );
        }, timeoutMs);
      }

      if (opts?.signal) {
        opts.signal.addEventListener(
          'abort',
          () => {
            this.pending.delete(requestId);
            if (pending.timer) clearTimeout(pending.timer);
            reject(new Error(`NexusBridge: comando '${command}' abortado.`));
          },
          { once: true },
        );
      }

      this.pending.set(requestId, pending);

      try {
        if (this.transport === 'tauri') {
          this.sendTauri(command, payload, requestId);
        } else {
          this.sendWebView2(command, payload, requestId);
        }
      } catch (err) {
        this.pending.delete(requestId);
        if (pending.timer) clearTimeout(pending.timer);
        reject(err);
      }
    });
  }

  private sendTauri(command: string, payload: unknown, requestId: string): void {
    // O protocolo Tauri envia o payload diretamente como argumentos do comando.
    void (invoke as unknown as <T = unknown>(
      cmd: string,
      args?: unknown,
    ) => Promise<T>)<TauriCommandResponse<unknown>>(command, payload).then(
      (response) => {
        const pending = this.pending.get(requestId);
        if (!pending) return;
        this.pending.delete(requestId);
        if (pending.timer) clearTimeout(pending.timer);
        pending.resolve({
          requestId,
          success: !!response.ok,
          data: response.data,
          error: response.error,
        });
      },
      (err) => {
        const pending = this.pending.get(requestId);
        if (!pending) return;
        this.pending.delete(requestId);
        if (pending.timer) clearTimeout(pending.timer);
        pending.reject(err instanceof Error ? err : new Error(String(err)));
      },
    );
  }

  private sendWebView2(command: string, payload: unknown, requestId: string): void {
    const webview = (window as any).chrome?.webview;
    if (!webview) {
      throw new Error('NexusBridge: WebView2 não disponível.');
    }

    // Formato exigido pelo dispatcher WebView2 (crates/nexus-webview-host/src/lib.rs):
    //   { "type": "<comando>", "requestId": "<id>", "params": <argumentos> }
    const message: NexusRequest & { params?: unknown } = {
      requestId,
      command,
      ...(payload !== undefined ? { params: payload } : {}),
    };

    webview.postMessage(JSON.stringify(message));
  }

  // ------------------------------------------------------------------
  // Recebimento (WebView2)
  // ------------------------------------------------------------------

  private setupWebView2(): void {
    const webview = (window as any).chrome?.webview;
    if (!webview) return;

    webview.addEventListener('message', (event: MessageEvent) => {
      let data: unknown;
      try {
        data =
          typeof event.data === 'string' ? JSON.parse(event.data) : event.data;
      } catch {
        return; // ignora mensagens inválidas
      }

      const obj = data as Record<string, unknown>;
      const requestId = obj['requestId'] as string | undefined;

      // Resposta de uma requisição pendente -> resolve/rejeita a Promise.
      if (requestId && typeof requestId === 'string') {
        const pending = this.pending.get(requestId);
        if (!pending) return; // resposta para requisição desconhecida/descartada
        this.pending.delete(requestId);
        if (pending.timer) clearTimeout(pending.timer);

        const error = obj['error'] as string | undefined;
        if (error) {
          pending.reject(new Error(error));
          return;
        }
        const { requestId: _rid, error: _err, ...rest } = obj;
        pending.resolve(rest);
        return;
      }

      // Eventos não solicitados (telemetria, etc.) -> distribuem a ouvintes.
      const type = obj['type'] as string | undefined;
      if (type) {
        this.emit(type, obj);
        return;
      }
    });
  }

  // ------------------------------------------------------------------
  // Utilitários
  // ------------------------------------------------------------------

  /** Cancela todas as requisições pendentes (desconexão/desmontagem). */
  dispose(): void {
    this.pending.forEach((pending) => {
      if (pending.timer) clearTimeout(pending.timer);
      pending.reject(new Error('NexusBridge: ponte descartada/desconectada.'));
    });
    this.pending.clear();
    this.listeners.clear();
    this.connected = false;
    this.emit('disconnected', { transport: this.transport });
  }
}

// --------------------------------------------------------------------------
// Instância singleton (usada pelos adaptadores LibraryService)
// --------------------------------------------------------------------------

export const nexusBridge = new NexusBridge({
  timeout: 10000,
});

export default nexusBridge;
