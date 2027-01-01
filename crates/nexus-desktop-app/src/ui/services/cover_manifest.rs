//! Cover manifest – registro persistente de capas baixadas.
//!
//! Mantém a associação entre biblioteca, capa local, URL de origem e metadados,
//! sobrevivendo a reinicializações do aplicativo.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::SystemTime;

/// Estado de validação de uma capa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoverValidationState {
    /// Imagem baixada e validada com sucesso.
    Valid,
    /// Download falhou ou arquivo inválido.
    Invalid,
    /// Ainda não baixado (pendente).
    Pending,
    /// Não foi encontrada nenhuma capa para esta biblioteca.
    NotFound,
}

/// Entrada do manifest de uma única capa.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoverEntry {
    /// ID estável da biblioteca (mesmo usado em Library.id).
    pub library_id: String,
    /// Nome da biblioteca.
    pub library_name: String,
    /// Fabricante/desenvolvedor, quando conhecido.
    pub manufacturer: Option<String>,
    /// Formato do instrumento (NKI, SFZ, EWI, etc.).
    pub format: Option<String>,
    /// Caminho local do arquivo de capa.
    pub local_path: PathBuf,
    /// URL de origem da capa (quando baixada da internet).
    pub source_url: Option<String>,
    /// Data em que a capa foi obtida.
    pub obtained_at: String,
    /// Estado de validação da imagem.
    pub validation_state: CoverValidationState,
    /// Motivo da ausência/falha (quando aplicável).
    pub failure_reason: Option<String>,
}

/// Manifesto persistente de todas as capas do NEXUS.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CoverManifest {
    entries: HashMap<String, CoverEntry>,
}

impl CoverManifest {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    /// Obtém a entrada de uma biblioteca, se existir.
    pub fn get(&self, library_id: &str) -> Option<&CoverEntry> {
        self.entries.get(library_id)
    }

    /// Insere ou atualiza uma entrada.
    pub fn insert(&mut self, entry: CoverEntry) {
        self.entries.insert(entry.library_id.clone(), entry);
    }

    /// Remove uma entrada.
    pub fn remove(&mut self, library_id: &str) -> Option<CoverEntry> {
        self.entries.remove(library_id)
    }

    /// Todas as entradas.
    pub fn entries(&self) -> impl Iterator<Item = &CoverEntry> {
        self.entries.values()
    }

    /// Número de entradas.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Gerencia leitura/escrita do arquivo de manifesto no disco.
pub struct CoverManifestStore {
    manifest_path: PathBuf,
    manifest: CoverManifest,
}

impl CoverManifestStore {
    pub fn new(manifest_path: PathBuf) -> Self {
        let manifest = if manifest_path.exists() {
            match std::fs::read_to_string(&manifest_path) {
                Ok(json) => serde_json::from_str(&json).unwrap_or_default(),
                Err(_) => CoverManifest::new(),
            }
        } else {
            CoverManifest::new()
        };
        Self {
            manifest_path,
            manifest,
        }
    }

    /// Retorna referência ao manifesto em memória.
    pub fn manifest(&self) -> &CoverManifest {
        &self.manifest
    }

    /// Retorna acesso mutável ao manifesto em memória.
    pub fn manifest_mut(&mut self) -> &mut CoverManifest {
        &mut self.manifest
    }

    /// Salva o manifesto no disco.
    pub fn save(&self) -> std::io::Result<()> {
        if let Some(parent) = self.manifest_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&self.manifest)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
        std::fs::write(&self.manifest_path, json)
    }

    /// Insere uma entrada e persiste.
    pub fn insert_entry(&mut self, entry: CoverEntry) -> std::io::Result<()> {
        self.manifest.insert(entry);
        self.save()
    }

    /// Remove uma entrada e persiste.
    pub fn remove_entry(&mut self, library_id: &str) -> std::io::Result<Option<CoverEntry>> {
        let removed = self.manifest.remove(library_id);
        self.save()?;
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn manifest_starts_empty() {
        let manifest = CoverManifest::new();
        assert!(manifest.is_empty());
        assert_eq!(manifest.len(), 0);
    }

    #[test]
    fn manifest_insert_and_get() {
        let mut manifest = CoverManifest::new();
        let entry = CoverEntry {
            library_id: "lib_1".to_string(),
            library_name: "Symphonic Strings".to_string(),
            manufacturer: Some("Example Co".to_string()),
            format: Some("NKI".to_string()),
            local_path: PathBuf::from("/covers/kontakt/lib_1.webp"),
            source_url: Some("https://example.com/covers/lib_1.webp".to_string()),
            obtained_at: SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_secs()
                .to_string(),
            validation_state: CoverValidationState::Valid,
            failure_reason: None,
        };
        manifest.insert(entry.clone());
        assert!(manifest.get("lib_1").is_some());
        assert_eq!(
            manifest.get("lib_1").unwrap().library_name,
            "Symphonic Strings"
        );
        assert_eq!(manifest.len(), 1);
    }

    #[test]
    fn manifest_store_round_trip() {
        let temp_dir = env::temp_dir().join("nexus_cover_manifest_test");
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let manifest_path = temp_dir.join("manifest.json");
        let mut store = CoverManifestStore::new(manifest_path.clone());

        let entry = CoverEntry {
            library_id: "lib_1".to_string(),
            library_name: "Test Lib".to_string(),
            manufacturer: None,
            format: Some("SFZ".to_string()),
            local_path: PathBuf::from("/covers/sfz/lib_1.png"),
            source_url: None,
            obtained_at: "0".to_string(),
            validation_state: CoverValidationState::Valid,
            failure_reason: None,
        };
        store.insert_entry(entry).unwrap();

        // Reload from disk
        let store2 = CoverManifestStore::new(manifest_path);
        assert!(store2.manifest().get("lib_1").is_some());
        assert_eq!(
            store2.manifest().get("lib_1").unwrap().library_name,
            "Test Lib"
        );

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
