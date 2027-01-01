//! Cover downloader service.
//!
//! Baixa capas de bibliotecas a partir de URLs, valida que o conteúdo baixado
//! é realmente uma imagem (evitando HTML/páginas de erro), armazena localmente
//! e mantém o manifesto atualizado.
//!
//! Todos os downloads acontecem em threads de background, nunca bloqueando a
//! UI nem a thread de áudio.

use crate::ui::services::cover_manifest::{CoverEntry, CoverManifestStore, CoverValidationState};
use reqwest::blocking::Client;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Erros do downloader de capas.
#[derive(Debug, thiserror::Error)]
pub enum CoverDownloadError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Conteúdo não é uma imagem válida: {0}")]
    InvalidImage(String),
    #[error("URL inválida: {0}")]
    InvalidUrl(String),
}

/// Resultado de uma tentativa de download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoverDownloadResult {
    /// Capa baixada e validada com sucesso.
    Downloaded(PathBuf),
    /// Capa já existia localmente, não foi necessário baixar.
    AlreadyCached(PathBuf),
    /// Não foi possível obter a capa.
    Failed(String),
}

/// Serviço de download de capas.
pub struct CoverDownloader {
    client: Client,
    covers_dir: PathBuf,
    pub manifest_store: CoverManifestStore,
}

impl CoverDownloader {
    /// Cria um novo downloader. O diretório de capas será
    /// `<config_dir>/library_covers/`.
    pub fn new(config_dir: &Path) -> Self {
        let covers_dir = config_dir.join("library_covers");
        let manifest_path = covers_dir.join("manifest.json");
        let manifest_store = CoverManifestStore::new(manifest_path);

        let _ = std::fs::create_dir_all(&covers_dir);

        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .user_agent("NEXUS-Sampler/0.1.0")
            .build()
            .unwrap_or_else(|_| Client::new());

        Self {
            client,
            covers_dir,
            manifest_store,
        }
    }

    /// Retorna o diretório de armazenamento das capas.
    pub fn covers_dir(&self) -> &Path {
        &self.covers_dir
    }

    /// Retorna referência ao manifesto de capas.
    pub fn manifest(&self) -> &crate::ui::services::cover_manifest::CoverManifest {
        self.manifest_store.manifest()
    }

    /// Verifica se já existe uma capa válida para a biblioteca.
    pub fn has_cover(&self, library_id: &str) -> bool {
        let manifest = self.manifest();
        manifest
            .get(library_id)
            .map(|e| e.validation_state == CoverValidationState::Valid)
            .unwrap_or(false)
    }

    /// Retorna o caminho local da capa, se houver uma válida.
    pub fn local_path(&self, library_id: &str) -> Option<&Path> {
        let manifest = self.manifest();
        manifest
            .get(library_id)
            .filter(|e| e.validation_state == CoverValidationState::Valid)
            .map(|e| e.local_path.as_path())
    }

    /// Baixa uma capa a partir de uma URL e a armazena localmente.
    ///
    /// O arquivo é salvo em `<covers_dir>/<format>/<library_id>.<ext>`.
    /// O conteúdo é validado tentando decodificá-lo como imagem.
    pub fn download_cover(
        &mut self,
        library_id: &str,
        library_name: &str,
        manufacturer: Option<&str>,
        format: Option<&str>,
        url: &str,
    ) -> Result<CoverDownloadResult, CoverDownloadError> {
        // Verifica se já existe uma capa válida
        if self.has_cover(library_id) {
            return Ok(CoverDownloadResult::AlreadyCached(
                self.local_path(library_id).unwrap().to_path_buf(),
            ));
        }

        // Valida URL
        let parsed_url: reqwest::Url = url
            .parse()
            .map_err(|_| CoverDownloadError::InvalidUrl(url.to_string()))?;

        // Baixa o conteúdo
        let response = self.client.get(parsed_url).send()?;
        let status = response.status();
        if !status.is_success() {
            return Ok(CoverDownloadResult::Failed(format!(
                "HTTP {}",
                status.as_u16()
            )));
        }

        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");

        // Verifica se parece ser uma imagem
        if !content_type.starts_with("image/") {
            return Ok(CoverDownloadResult::Failed(format!(
                "Conteúdo não é imagem: {}",
                content_type
            )));
        }

        let bytes = response.bytes()?;

        // Valida tentando decodificar como imagem
        let image_format = image::guess_format(&bytes).map_err(|e| {
            CoverDownloadError::InvalidImage(format!("Não é uma imagem válida: {}", e))
        })?;

        // Determina extensão com base no formato detectado
        let ext = match image_format {
            image::ImageFormat::Jpeg => "jpg",
            image::ImageFormat::Png => "png",
            image::ImageFormat::WebP => "webp",
            image::ImageFormat::Gif => "gif",
            image::ImageFormat::Bmp => "bmp",
            _ => "bin",
        };

        // Cria subdiretório por formato
        let format_dir = format.unwrap_or("unknown");
        let safe_format: String = format_dir
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        let dir = self.covers_dir.join(&safe_format);
        std::fs::create_dir_all(&dir)?;

        // Nome do arquivo baseado no library_id
        let file_name = format!("{}.{}", library_id, ext);
        let file_path = dir.join(&file_name);

        // Salva o arquivo
        std::fs::write(&file_path, &bytes)?;

        // Registra no manifesto
        let obtained_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            .to_string();

        let entry = CoverEntry {
            library_id: library_id.to_string(),
            library_name: library_name.to_string(),
            manufacturer: manufacturer.map(|s| s.to_string()),
            format: format.map(|s| s.to_string()),
            local_path: file_path.clone(),
            source_url: Some(url.to_string()),
            obtained_at,
            validation_state: CoverValidationState::Valid,
            failure_reason: None,
        };

        self.manifest_store.insert_entry(entry)?;

        Ok(CoverDownloadResult::Downloaded(file_path))
    }

    /// Registra que uma biblioteca não tem capa disponível.
    pub fn mark_not_found(
        &mut self,
        library_id: &str,
        library_name: &str,
        manufacturer: Option<&str>,
        format: Option<&str>,
        reason: &str,
    ) -> std::io::Result<()> {
        let obtained_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            .to_string();

        let entry = CoverEntry {
            library_id: library_id.to_string(),
            library_name: library_name.to_string(),
            manufacturer: manufacturer.map(|s| s.to_string()),
            format: format.map(|s| s.to_string()),
            local_path: PathBuf::new(),
            source_url: None,
            obtained_at,
            validation_state: CoverValidationState::NotFound,
            failure_reason: Some(reason.to_string()),
        };

        self.manifest_store.insert_entry(entry)
    }

    /// Registra uma falha de download.
    pub fn mark_failed(
        &mut self,
        library_id: &str,
        library_name: &str,
        manufacturer: Option<&str>,
        format: Option<&str>,
        reason: &str,
    ) -> std::io::Result<()> {
        let obtained_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            .to_string();

        let entry = CoverEntry {
            library_id: library_id.to_string(),
            library_name: library_name.to_string(),
            manufacturer: manufacturer.map(|s| s.to_string()),
            format: format.map(|s| s.to_string()),
            local_path: PathBuf::new(),
            source_url: None,
            obtained_at,
            validation_state: CoverValidationState::Invalid,
            failure_reason: Some(reason.to_string()),
        };

        self.manifest_store.insert_entry(entry)
    }

    /// Remove a capa registrada de uma biblioteca.
    pub fn remove_cover(&mut self, library_id: &str) -> std::io::Result<()> {
        // Também remove o arquivo local, se existir
        if let Some(path) = self.local_path(library_id) {
            let _ = std::fs::remove_file(path);
        }
        let _ = self.manifest_store.remove_entry(library_id);
        Ok(())
    }

    /// Salva o manifesto no disco.
    pub fn save(&self) -> std::io::Result<()> {
        self.manifest_store.save()
    }
}

impl Default for CoverDownloader {
    fn default() -> Self {
        let config_dir = std::env::temp_dir().join("nexus-sampler");
        Self::new(&config_dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn downloader_starts_empty() {
        let temp_dir = env::temp_dir().join("nexus_cover_downloader_test");
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let downloader = CoverDownloader::new(&temp_dir);
        assert!(!downloader.has_cover("lib_nonexistent"));
        assert!(downloader.local_path("lib_nonexistent").is_none());
        assert_eq!(downloader.manifest().len(), 0);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn mark_not_found_and_valid() {
        let temp_dir = env::temp_dir().join("nexus_cover_downloader_test2");
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let mut downloader = CoverDownloader::new(&temp_dir);

        // Marca como não encontrada
        downloader
            .mark_not_found("lib_1", "Test Lib", None, None, "Sem imagem na internet")
            .unwrap();
        assert!(!downloader.has_cover("lib_1"));
        assert_eq!(
            downloader.manifest().get("lib_1").unwrap().validation_state,
            CoverValidationState::NotFound
        );

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
