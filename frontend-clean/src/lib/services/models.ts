// Modelos de dados compartilhados entre frontend e backend Rust.
// Estas estruturas espelham os modelos Rust (Library, BrowserInstrument, etc.)
// e são usadas tanto nos comandos IPC quanto nos componentes Svelte.

export interface Library {
  id: string;
  creator_id: string;
  name: string;
  cover_path: string | null;
  description: string | null;
  category_ids: string[];
  instrument_ids: string[];
}

export interface BrowserInstrument {
  id: string;
  category_id: string;
  name: string;
  instrument_type: string;
  format: string;
  library_id: string;
  creator_id: string;
  file_path: string;
  articulation_names: string[];
}

export interface Creator {
  id: string;
  name: string;
  cover_path: string | null;
  library_ids: string[];
}

export interface Category {
  id: string;
  library_id: string;
  name: string;
  instrument_ids: string[];
}

export interface LibraryCollection {
  creators: Creator[];
  libraries: Library[];
  categories: Category[];
  instruments: BrowserInstrument[];
}
