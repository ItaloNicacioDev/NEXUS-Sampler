// ============================================================================
// MemoryLibraryServiceAdapter — Adaptador em memória (desenvolvimento/teste)
// ============================================================================
// Implementa LibraryService com dados em memória. Útil para validar a UI
// antes do adaptador Tauri/WebView2 ser conectado ao backend Rust.
// NÃO usar dados fictícios na versão final — este adapter é apenas para
// desenvolvimento isolado do frontend.

import type { LibraryInfo, InstrumentInfo, LibraryFilters } from './libraryService';
import { LibraryServiceError } from './libraryService';

const MOCK_LIBRARIES: LibraryInfo[] = [
  {
    id: 'lib_kontakt_piano',
    name: 'Kontakt Piano Library',
    creator: 'Native Instruments',
    format: 'NKI',
    instrumentCount: 12,
    coverPath: null,
    coverUrl: null,
    indexed: true,
    status: 'installed',
  },
  {
    id: 'lib_sfz_orchestra',
    name: 'SFZ Orchestra',
    creator: 'Community',
    format: 'SFZ',
    instrumentCount: 24,
    coverPath: null,
    coverUrl: null,
    indexed: true,
    status: 'installed',
  },
  {
    id: 'lib_decent_sampler',
    name: 'Decent Sampler Collection',
    creator: 'Various',
    format: 'DSPRESET',
    instrumentCount: 8,
    coverPath: null,
    coverUrl: null,
    indexed: true,
    status: 'installed',
  },
  {
    id: 'lib_audio_samples',
    name: 'Audio Samples',
    creator: 'User',
    format: 'WAV',
    instrumentCount: 5,
    coverPath: null,
    coverUrl: null,
    indexed: true,
    status: 'installed',
  },
];

const MOCK_INSTRUMENTS: Record<string, InstrumentInfo[]> = {
  lib_kontakt_piano: [
    {
      id: 'inst_kp_grand',
      name: 'Grand Piano',
      format: 'NKI',
      libraryId: 'lib_kontakt_piano',
      libraryName: 'Kontakt Piano Library',
      filePath: '/samples/Kontakt Piano/Grand Piano.nki',
      articulationNames: ['Sustain', 'Staccato'],
    },
    {
      id: 'inst_kp_upright',
      name: 'Upright Piano',
      format: 'NKI',
      libraryId: 'lib_kontakt_piano',
      libraryName: 'Kontakt Piano Library',
      filePath: '/samples/Kontakt Piano/Upright.nki',
      articulationNames: ['Sustain'],
    },
  ],
  lib_sfz_orchestra: [
    {
      id: 'inst_sfz_violin',
      name: 'Violin Section',
      format: 'SFZ',
      libraryId: 'lib_sfz_orchestra',
      libraryName: 'SFZ Orchestra',
      filePath: '/samples/SFZ Orchestra/Violin.sfz',
      articulationNames: ['Sustain', 'Pizzicato', 'Tremolo'],
    },
    {
      id: 'inst_sfz_cello',
      name: 'Cello Section',
      format: 'SFZ',
      libraryId: 'lib_sfz_orchestra',
      libraryName: 'SFZ Orchestra',
      filePath: '/samples/SFZ Orchestra/Cello.sfz',
      articulationNames: ['Sustain', 'Legato'],
    },
  ],
};

export class MemoryLibraryServiceAdapter {
  private libraries: LibraryInfo[] = [...MOCK_LIBRARIES];
  private instruments: Record<string, InstrumentInfo[]> = { ...MOCK_INSTRUMENTS };
  private loading = false;
  private error: string | null = null;

  async listLibraries(): Promise<LibraryInfo[]> {
    this.simulateDelay();
    return [...this.libraries];
  }

  async getLibrary(id: string): Promise<LibraryInfo | null> {
    this.simulateDelay();
    return this.libraries.find(l => l.id === id) || null;
  }

  async listInstruments(libraryId: string): Promise<InstrumentInfo[]> {
    this.simulateDelay();
    return [...(this.instruments[libraryId] || [])];
  }

  async getInstrument(id: string): Promise<InstrumentInfo | null> {
    this.simulateDelay();
    for (const insts of Object.values(this.instruments)) {
      const found = insts.find(i => i.id === id);
      if (found) return found;
    }
    return null;
  }

  async addLibraryDirectory(_path: string): Promise<void> {
    this.simulateDelay();
    // Em memória, apenas simula
  }

  async removeLibrary(_id: string): Promise<void> {
    this.simulateDelay();
  }

  async rescanLibrary(_id: string): Promise<void> {
    this.simulateDelay();
  }

  async searchInstruments(query: string): Promise<InstrumentInfo[]> {
    this.simulateDelay();
    const q = query.toLowerCase();
    const all = Object.values(this.instruments).flat();
    return all.filter(i => i.name.toLowerCase().includes(q));
  }

  async getCoverUrl(_libraryId: string): Promise<string | null> {
    // Sem capas reais ainda no adaptador de memória
    return null;
  }

  async refreshCovers(): Promise<void> {
    this.simulateDelay();
  }

  isLoading(): boolean {
    return this.loading;
  }

  getError(): string | null {
    return this.error;
  }

  private simulateDelay(): Promise<void> {
    return new Promise(r => setTimeout(r, 300));
  }
}

export function createMemoryLibraryService() {
  return new MemoryLibraryServiceAdapter();
}
