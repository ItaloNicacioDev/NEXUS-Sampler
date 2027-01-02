// ============================================================================
// settingsAdapter — Adaptes de ambiente para a tela de Configurações
// ============================================================================
//
// Funcionalidades que dependem do ambiente de hospedagem (Standalone Tauri
// ou VST3 WebView2) e não possuem comando Rust dedicado:
//  - Seletor nativo de pasta (Tauri: @tauri-apps/api/dialog, allowlist dialog.open).
//  - Detecção do transporte ativo (via nexusBridge).
//
// Nenhum comando Rust é inventado aqui.
// ============================================================================

import { open } from '@tauri-apps/api/dialog';
import { nexusBridge } from './nexusBridge';

export function isTauriEnvironment(): boolean {
  return typeof window !== 'undefined' && !!(window as any).__TAURI__;
}

export function libraryServiceIsTauri(): boolean {
  return nexusBridge.getTransport() === 'tauri';
}

/** Abre o seletor nativo de pasta (apenas Standalone Tauri). */
export async function openFolderDialog(): Promise<string | null> {
  if (typeof window === 'undefined' || !isTauriEnvironment()) {
    return null;
  }
  const selected = await open({ directory: true, multiple: false });
  return typeof selected === 'string' ? selected : null;
}
