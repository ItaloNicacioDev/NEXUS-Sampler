//! Desktop application for NEXUS Sampler.
//!
//! egui-based UI with CPAL audio backend, native file dialog (rfd),
//! and real MIDI input (midir). All audio thread communication uses
//! lock-free channels to avoid blocking the real-time thread.
//!
//! Phase 2.4.10: Professional UI with Kontakt-like layout:
//! - Header bar (top, 56px): NEXUS logo, tabs
//! - Left sidebar (260px): search + filters
//! - Main center area: library browser or instrument screen
//! - Bottom keyboard bar (96px): MIDI keyboard

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::Sender;
use egui::Context;
use nexus_audio_engine::AudioEngine;
use nexus_core::MidiMessage;
use nexus_instrument_engine::InstrumentId;
use nexus_midi_engine::MidiEngine;
use nexus_sample_engine::{AudioCommand, MemoryBudget, SampleEngine};
use nexus_settings::Settings;
use rfd::FileDialog;
use std::path::PathBuf;

pub mod app_state;
pub mod tauri_app;
pub mod tauri_commands;
pub mod ui;

use crate::ui::navigation::{AppTab, Navigation};
use crate::ui::play::{
    articulation_view::ArticulationView,
    instrument_view::InstrumentView,
    key_switch_visualizer::KeySwitchVisualizer,
    library_grid::LibraryGrid,
    midi_keyboard::MidiKeyboard,
    midi_visualizer::MidiVisualizer,
    parameter_panel::ParameterPanel,
    sound_panel::SoundPanel,
};
use crate::ui::services::{
    cover_find::find_best_cover,
    instrument_loader::InstrumentLoaderService,
    library_manager::LibraryManager,
    library_scan::{LibraryScanService, ScanMessage},
    notifications::NotificationManager,
    persistence::PersistenceManager,
};
use crate::ui::theme::Theme;

/// Desktop application with real-time audio and MIDI.
pub struct DesktopApp {
    // Audio / MIDI
    audio_engine: AudioEngine,
    settings: Settings,
    is_audio_running: bool,
    command_tx: Option<Sender<AudioCommand>>,
    stream: Option<cpal::Stream>,
    midi_engine: Option<MidiEngine>,
    available_midi_ports: Vec<String>,
    selected_midi_port: Option<String>,
    loaded_instrument: Option<String>,
    notifications: NotificationManager,

    // UI state
    theme: Theme,
    navigation: Navigation,
    loader: InstrumentLoaderService,
    library_manager: LibraryManager,
    library_browser: crate::ui::library::library_browser::LibraryBrowser,
    persistence: PersistenceManager,

    sidebar_open: bool,

    library_scan_service: LibraryScanService,
    scan_error: Option<String>,

    selected_instrument_id: Option<String>,
    selected_library_id: Option<String>,
    /// Estado de navegação da aba Biblioteca: provedores → bibliotecas → instrumentos.
    biblioteca_view: BibliotecaView,
    /// ID (engine) do instrumento atualmente carregado no Play Mode.
    loaded_instrument_id: Option<InstrumentId>,

    instrument_view: InstrumentView,
    articulation_view: ArticulationView,
    parameter_panel: ParameterPanel,
    midi_visualizer: MidiVisualizer,
    key_switch_visualizer: KeySwitchVisualizer,
    midi_keyboard: MidiKeyboard,
    sound_panel: SoundPanel,

    library_grid: LibraryGrid,

    search_filter: crate::ui::library::search_filter::SearchFilter,
    favorites_recents: crate::ui::library::favorites::FavoritesRecents,
    manage_dialog: crate::ui::library::manage_dialog::ManageDialog,

    settings_open: bool,
    settings_tab: SettingsTab,

    gear_rect: Option<egui::Rect>,

    filter_states: std::collections::HashMap<String, bool>,

    library_cover_cache: crate::ui::shared::cover::CoverCache,

    cover_downloader: crate::ui::services::cover_downloader::CoverDownloader,

    /// Texturas de cards de formato de áudio (carregadas sob demanda).
    format_textures: std::collections::HashMap<String, egui::TextureHandle>,
    format_textures_loaded: bool,

    /// Armazenamento persistente de capas (cópia gerenciada + manifesto).
    cover_store: crate::ui::services::cover_store::CoverStore,
}

/// Settings window tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Appearance,
    Libraries,
    Audio,
    Midi,
}

impl SettingsTab {
    pub fn label(self) -> &'static str {
        match self {
            SettingsTab::Appearance => "Aparência",
            SettingsTab::Libraries => "Bibliotecas",
            SettingsTab::Audio => "Áudio",
            SettingsTab::Midi => "MIDI",
        }
    }
}

/// Estado de navegação da aba Biblioteca.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum BibliotecaViewState {
    #[default]
    /// Tela principal: cards de provedores de formato (Kontakt, SFZ, etc.).
    Providers,
    /// Bibliotecas de um formato específico.
    Libraries(String), // format label
    /// Instrumentos de uma biblioteca específica.
    Instruments(String), // library id
}

/// Tela de navegação da Biblioteca com estado persistente entre frames.
#[derive(Debug, Clone, Default)]
pub struct BibliotecaView {
    pub state: BibliotecaViewState,
    /// Instrumento selecionado na lista de instrumentos.
    pub selected_instrument_id: Option<String>,
}

impl BibliotecaView {
    pub fn new() -> Self {
        Self::default()
    }

    /// Volta para a tela anterior na navegação.
    pub fn back(&mut self) {
        match &self.state {
            BibliotecaViewState::Libraries(_) => {
                self.state = BibliotecaViewState::Providers;
                self.selected_instrument_id = None;
            }
            BibliotecaViewState::Instruments(_) => {
                // Volta para provedores (o usuario pode navegar de volta pelos provedores)
                self.state = BibliotecaViewState::Providers;
                self.selected_instrument_id = None;
            }
            BibliotecaViewState::Providers => {}
        }
    }

    /// Seleciona um provedor de formato e vai para a tela de bibliotecas.
    pub fn select_provider(&mut self, format_label: String) {
        self.state = BibliotecaViewState::Libraries(format_label);
        self.selected_instrument_id = None;
    }

    /// Seleciona uma biblioteca e vai para a tela de instrumentos.
    pub fn select_library(&mut self, library_id: String) {
        self.state = BibliotecaViewState::Instruments(library_id);
    }
}

impl DesktopApp {
    pub fn new() -> Self {
        let config_dir = std::env::temp_dir().join("nexus-sampler");
        let persistence = PersistenceManager::new(config_dir.clone());

        let app_state = persistence.load().unwrap_or_default();

        let mut app = Self {
            audio_engine: AudioEngine::default(),
            settings: Settings::default(),
            is_audio_running: false,
            command_tx: None,
            stream: None,
            midi_engine: None,
            available_midi_ports: Vec::new(),
            selected_midi_port: None,
            loaded_instrument: None,
            notifications: NotificationManager::new(),

            theme: Theme::default(),
            navigation: Navigation::new(),
            loader: InstrumentLoaderService::new(),
            library_manager: LibraryManager::new(),
            library_browser: crate::ui::library::library_browser::LibraryBrowser::new(),
            persistence,

            sidebar_open: true,

            library_scan_service: LibraryScanService::new(),
            scan_error: None,

            selected_instrument_id: None,
            selected_library_id: None,
            biblioteca_view: BibliotecaView::new(),
            loaded_instrument_id: None,

            instrument_view: InstrumentView::new(),
            articulation_view: ArticulationView::new(),
            parameter_panel: ParameterPanel::new(),
            midi_visualizer: MidiVisualizer::new(),
            key_switch_visualizer: KeySwitchVisualizer::new(),
            midi_keyboard: MidiKeyboard::new(),
            sound_panel: SoundPanel::new(),

            library_grid: LibraryGrid::new(),

            search_filter: crate::ui::library::search_filter::SearchFilter::new(),
            favorites_recents: crate::ui::library::favorites::FavoritesRecents::new(),
            manage_dialog: crate::ui::library::manage_dialog::ManageDialog::new(),

            settings_open: false,
            settings_tab: SettingsTab::default(),
            gear_rect: None,

            filter_states: std::collections::HashMap::from([
                ("Todos".to_string(), true),
                ("WAV / AIFF / FLAC / OPUS".to_string(), false),
                ("SFZ".to_string(), false),
                ("Kontakt (NKI/NKM/NCW/NICNT)".to_string(), false),
                ("EastWest (EWI)".to_string(), false),
                ("Decent Sampler (DSPRESET/DSLIBRARY)".to_string(), false),
            ]),

            library_cover_cache: crate::ui::shared::cover::CoverCache::new(),

            cover_downloader: crate::ui::services::cover_downloader::CoverDownloader::new(
                &config_dir,
            ),

            format_textures: std::collections::HashMap::new(),
            format_textures_loaded: false,

            cover_store: crate::ui::services::cover_store::CoverStore::new(
                config_dir.clone(),
            ),
        };

        // Ensure cover storage directories exist and load manifest.
        app.cover_store.ensure_dirs().ok();
        app.cover_store.load().ok();

        for dir in &app_state.library_dirs {
            app.library_manager.add_library_dir(dir.clone());
        }
        app.library_manager.collection = app_state.library_collection;

        app
    }

    pub fn init_audio(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or("No output device available")?;
        let config = device.default_output_config()?;

        let sample_rate = config.sample_rate().0 as u32;
        let channels = config.channels() as usize;
        let buffer_size = match config.buffer_size() {
            cpal::SupportedBufferSize::Range { max, .. } => *max as usize,
            cpal::SupportedBufferSize::Unknown => 512,
        };

        let mut mono_buffer = vec![0.0f32; buffer_size];

        let (command_tx, command_rx) = crossbeam_channel::unbounded::<AudioCommand>();
        let (midi_tx, midi_rx) = crossbeam_channel::unbounded::<MidiMessage>();

        let mut midi_engine = MidiEngine::new(midi_tx);
        midi_engine.start();

        let mut se = SampleEngine::new(sample_rate, 64, MemoryBudget::default());

        self.midi_engine = Some(midi_engine);
        self.command_tx = Some(command_tx);

        let channels_for_closure = channels;

        let stream = device.build_output_stream(
            &config.into(),
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let mono_slice = &mut mono_buffer;
                let frames = data.len() / channels_for_closure;
                let mono_len = frames.min(mono_slice.len());

                loop {
                    match midi_rx.try_recv() {
                        Ok(msg) => {
                            se.handle_midi_event(msg);
                        }
                        Err(_) => break,
                    }
                }

                se.process_audio_commands(&command_rx);

                let mono_slice = &mut mono_slice[..mono_len];
                for s in mono_slice.iter_mut() {
                    *s = 0.0;
                }
                se.process(mono_slice);

                let vol = 1.0f32;
                for i in 0..mono_len {
                    let mixed = mono_slice[i] * vol;
                    for ch in 0..channels_for_closure {
                        data[i * channels_for_closure + ch] = mixed;
                    }
                }
            },
            |err| eprintln!("Audio stream error: {}", err),
            None,
        )?;

        stream.play()?;
        self.stream = Some(stream);
        self.is_audio_running = true;

        self.audio_engine = AudioEngine::new(nexus_audio_engine::AudioEngineConfig {
            sample_rate,
            buffer_size: buffer_size as usize,
            num_channels: channels as u16,
        });

        Ok(())
    }

    fn send_command(&self, cmd: AudioCommand) {
        if let Some(ref tx) = self.command_tx {
            let _ = tx.try_send(cmd);
        }
    }

    pub fn load_instrument_dialog(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let file = FileDialog::new()
            .add_filter("WAV Audio", &["wav"])
            .add_filter("AIFF Audio", &["aiff", "aif"])
            .add_filter("FLAC Audio", &["flac"])
            .pick_file();

        if let Some(path) = file {
            let path_str = path.to_string_lossy().to_string();
            self.send_command(AudioCommand::LoadWav {
                path: path_str.clone(),
            });
            self.loaded_instrument = Some(path_str);
        }
        Ok(())
    }

    pub fn load_instrument(&mut self, path: &str) -> Result<(), Box<dyn std::error::Error>> {
        self.send_command(AudioCommand::LoadWav {
            path: path.to_string(),
        });
        self.loaded_instrument = Some(path.to_string());
        Ok(())
    }

    fn load_instrument_by_id(&mut self, id: &str) {
        if let Some(inst) = self
            .library_manager
            .collection
            .instruments
            .iter()
            .find(|i| i.id == id)
        {
            let path = inst.file_path.clone();
            self.selected_instrument_id = Some(id.to_string());
            self.loaded_instrument = Some(id.to_string());
            // Carregamento real via loader assíncrono (todos os formatos),
            // nunca apenas WAV. A transição para o Play Mode acontece em
            // poll_loader quando o carregamento completa.
            self.load_instrument_async(path);
        }
    }

    fn save_library_state(&mut self) {
        let state = crate::ui::services::persistence::AppState {
            schema_version: crate::ui::services::persistence::SCHEMA_VERSION,
            library_collection: self.library_manager.collection.clone(),
            favorite_instrument_ids: self.favorites_recents.favorites.clone(),
            recent_instrument_ids: self.favorites_recents.recents.clone(),
            library_dirs: self.library_manager.library_dirs.clone(),
            window_size: None,
            theme_variant: "Dark".to_string(),
        };
        let _ = self.persistence.save(&state);
    }

    fn show_instrument_screen(&mut self, ui: &mut egui::Ui) {
        self.show_performance_area(ui);
    }

    pub fn midi_note_on(&mut self, note: u8, velocity: u8, channel: u8) {
        self.send_command(AudioCommand::NoteOn {
            note,
            velocity,
            channel,
        });
        self.midi_keyboard.note_on(note);
        self.midi_visualizer.process_message(&MidiMessage::NoteOn {
            note,
            velocity,
            channel,
        });
    }

    pub fn midi_note_off(&mut self, note: u8, channel: u8) {
        self.send_command(AudioCommand::NoteOff { note, channel });
        self.midi_keyboard.note_off(note);
        self.midi_visualizer.process_message(&MidiMessage::NoteOff {
            note,
            velocity: 0,
            channel,
        });
    }

    pub fn init_midi(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let midi_engine = self.midi_engine.as_mut().ok_or("Audio not initialized")?;
        midi_engine.scan_ports();
        self.available_midi_ports = midi_engine.ports().iter().map(|p| p.name.clone()).collect();
        Ok(())
    }

    pub fn connect_midi_port(
        &mut self,
        port_index: usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let midi_engine = self.midi_engine.as_mut().ok_or("MIDI engine not initialized")?;
        midi_engine.connect(port_index)?;
        self.selected_midi_port = midi_engine.selected_port_name();
        Ok(())
    }

    pub fn disconnect_midi(&mut self) {
        if let Some(ref mut engine) = self.midi_engine {
            engine.disconnect();
        }
        self.selected_midi_port = None;
    }

    pub fn is_audio_running(&self) -> bool {
        self.is_audio_running
    }

    pub fn loaded_instrument(&self) -> Option<&str> {
        self.loaded_instrument.as_deref()
    }

    pub fn midi_ports(&self) -> &[String] {
        &self.available_midi_ports
    }

    pub fn selected_midi_port(&self) -> Option<&str> {
        self.selected_midi_port.as_deref()
    }

    pub fn toggle_sidebar(&mut self) {
        self.sidebar_open = !self.sidebar_open;
    }

    pub fn is_sidebar_open(&self) -> bool {
        self.sidebar_open
    }

    fn poll_loader(&mut self) {
        self.loader.poll();
        match self.loader.state() {
            crate::ui::services::instrument_loader::LoaderServiceState::Loaded(id) => {
                if let Some(def) = self.loader.engine().get_instrument(*id) {
                    self.instrument_view.set_instrument((*def).clone());
                    self.loaded_instrument = Some(def.name.clone());
                    self.loaded_instrument_id = Some(*id);
                    // Entra automaticamente no Play Mode quando o instrumento carrega.
                    self.navigation.active_tab = AppTab::Play;
                    let zones: Vec<nexus_instrument_engine::MappedZone> = def
                        .zones
                        .iter()
                        .map(|z| nexus_instrument_engine::MappedZone {
                            lokey: z.lokey,
                            hikey: z.hikey,
                            lovel: z.lovel,
                            hivel: z.hivel,
                            pitch_keycenter: z.pitch_keycenter,
                            sample_path: std::path::PathBuf::from(&z.sample_path),
                            sample_offset_frames: z.sample_offset_frames,
                            sample_length_frames: z.sample_length_frames,
                            loop_start: z.loop_start,
                            loop_end: z.loop_end,
                            articulation: z.articulation.clone(),
                            round_robin_group: z.round_robin_group.clone(),
                            keyswitch_note: z.keyswitch_note,
                        })
                        .collect();
                    let ks_notes: Vec<nexus_core::NoteNumber> = def
                        .keyswitches
                        .iter()
                        .map(|k| k.note)
                        .collect();
                    let note_range = if !zones.is_empty() {
                        let min = zones.iter().map(|z| z.lokey).min().unwrap_or(0);
                        let max = zones.iter().map(|z| z.hikey).max().unwrap_or(127);
                        (min, max)
                    } else {
                        (0, 127)
                    };
                    self.midi_keyboard
                        .from_instrument(&zones, &ks_notes, note_range);
                    self.parameter_panel.from_instrument(&def);
                    self.notifications
                        .success(format!("Instrumento carregado: {}", def.name));
                }
            }
            crate::ui::services::instrument_loader::LoaderServiceState::Failed(_, msg) => {
                self.instrument_view
                    .set_load_state(nexus_instrument_engine::InstrumentLoadState::Failed);
                eprintln!("Instrument load failed: {}", msg);
                self.notifications
                    .error(format!("Falha ao carregar: {}", msg));
            }
            _ => {}
        }
    }

    pub fn load_instrument_async(&mut self, path: std::path::PathBuf) {
        self.loader.load_instrument_async(path);
    }

    fn start_library_scan(&mut self, dir: PathBuf) {
        self.scan_error = None;
        if !self.library_scan_service.start(dir.clone()) {
            self.notifications
                .warning("Varredura já em andamento".to_string());
            return;
        }
        let name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Pasta")
            .to_string();
        self.notifications.info(format!(
            "Varredurando \"{}\" em segundo plano…",
            name
        ));
    }

    fn hash_dir(&self, dir: &std::path::Path) -> u64 {
        let dir_str = dir.to_string_lossy().to_string();
        dir_str
            .bytes()
            .fold(0u64, |acc, b| acc.wrapping_add(b as u64).wrapping_mul(31))
    }

    /// Formato atualmente selecionado nos cards de filtro.
    ///
    /// Retorna `None` quando "Todos" (ou nenhum) está ativo, ou seja, sem
    /// filtro de formato — todos os resultados são mostrados. Nunca hardcoda
    /// SFZ: o estado inicial é "Todos".
    pub fn selected_format(&self) -> Option<&str> {
        for (label, active) in &self.filter_states {
            if *active && label != "Todos" {
                return Some(label.as_str());
            }
        }
        None
    }

    fn copy_cover_to_storage(
        &mut self,
        lib_id: &str,
        lib_name: &str,
        cover_path: &std::path::Path,
    ) {
        if self.cover_downloader.has_cover(lib_id) {
            return;
        }

        let format = cover_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_uppercase());

        let ext = cover_path.extension().and_then(|e| e.to_str()).unwrap_or("bin");
        let format_dir = format.unwrap_or_default();
        let safe_format: String = format_dir
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        let dir = self
            .cover_downloader
            .covers_dir()
            .join(&safe_format);
        let _ = std::fs::create_dir_all(&dir);
        let file_name = format!("{}.{}", lib_id, ext);
        let dest_path = dir.join(&file_name);

        match std::fs::copy(cover_path, &dest_path) {
            Ok(_) => {
                let obtained_at = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs()
                    .to_string();

                let entry = crate::ui::services::cover_manifest::CoverEntry {
                    library_id: lib_id.to_string(),
                    library_name: lib_name.to_string(),
                    manufacturer: None,
                    format: Some(format_dir.clone()),
                    local_path: dest_path.clone(),
                    source_url: None,
                    obtained_at,
                    validation_state:
                        crate::ui::services::cover_manifest::CoverValidationState::Valid,
                    failure_reason: None,
                };

                let _ = self
                    .cover_downloader
                    .manifest_store
                    .insert_entry(entry);

                if let Some(lib) = self
                    .library_manager
                    .collection
                    .libraries
                    .iter_mut()
                    .find(|l| l.id == lib_id)
                {
                    lib.cover_path = Some(dest_path);
                }
            }
            Err(e) => {
                eprintln!("Falha ao copiar capa para armazenamento permanente: {}", e);
            }
        }
    }

    /// Subpasta de capas (`kontakt`/`eastwest`/`decent_sampler`/`sfz`/`audio`)
    /// a ser usada para o armazenamento gerenciado de uma biblioteca.
    fn library_cover_format_hint(&self, lib_id: &str) -> String {
        self.library_manager
            .collection
            .libraries
            .iter()
            .find(|l| l.id == lib_id)
            .and_then(|l| {
                l.instrument_ids.iter().find_map(|inst_id| {
                    self.library_manager
                        .collection
                        .instruments
                        .iter()
                        .find(|i| i.id == *inst_id)
                })
            })
            .and_then(|inst| {
                inst.file_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_lowercase())
            })
            .map(|ext| match ext.as_str() {
                "nki" | "nkm" | "nkx" | "nkc" | "nicnt" => "kontakt".to_string(),
                "ewi" => "eastwest".to_string(),
                "dspreset" | "dslibrary" => "decent_sampler".to_string(),
                "sfz" => "sfz".to_string(),
                _ => "audio".to_string(),
            })
            .unwrap_or_else(|| "audio".to_string())
    }

    /// Descobre a capa de uma pasta de biblioteca, copia-a para o
    /// armazenamento gerenciado (`cover_store`) e aponta
    /// `Library.cover_path` para a cópia gerenciada.
    ///
    /// Assim a capa persiste entre reinicializações mesmo que o arquivo
    /// original seja movido, e o manifesto de capas fica atualizado.
    fn register_cover_for_dir(&mut self, dir: &std::path::Path) {
        let lib_id = format!(
            "lib_{}",
            crate::ui::services::library_manager::hash_str(&dir.to_string_lossy().to_string())
        );
        if self.cover_store.stored_cover_path(&lib_id).is_some() {
            return; // Capa já gerenciada.
        }
        let Some(cover_path) = find_best_cover(dir) else {
            return;
        };

        let format_hint = self.library_cover_format_hint(&lib_id);
        let lib_name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Biblioteca")
            .to_string();

        match self
            .cover_store
            .register_cover(&lib_id, &cover_path, &format_hint, false)
        {
            Ok(Some(dest_path)) => {
                if let Some(lib) = self
                    .library_manager
                    .collection
                    .libraries
                    .iter_mut()
                    .find(|l| l.id == lib_id)
                {
                    lib.cover_path = Some(dest_path.clone());
                }
                let _ = self.cover_store.save();
                eprintln!(
                    "Capa registrada para {}: {:?} -> {:?}",
                    lib_name, cover_path, dest_path
                );
            }
            Ok(None) => {
                eprintln!("Falha ao copiar capa para {:?}", cover_path);
            }
            Err(e) => {
                eprintln!("Falha ao registrar capa para {:?}: {}", cover_path, e);
            }
        }
    }

    fn show_settings_window(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();

        ui.horizontal(|ui| {
            // Left panel: tabs (fixed width, vertical stack)
            ui.vertical(|ui| {
                ui.set_min_width(150.0);
                ui.set_max_width(150.0);
                ui.add_space(8.0);

                for tab in [
                    SettingsTab::Appearance,
                    SettingsTab::Libraries,
                    SettingsTab::Audio,
                    SettingsTab::Midi,
                ] {
                    let is_active = self.settings_tab == tab;

                    // Draw active tab background behind the actual button rect
                    let response = ui.add(
                        egui::Button::new(
                            egui::RichText::new(tab.label())
                                .strong()
                                .color(if is_active {
                                    egui::Color32::WHITE
                                } else {
                                    theme.text_secondary
                                }),
                        )
                        .fill(if is_active {
                            theme.accent
                        } else {
                            theme.bg_surface
                        })
                        .sense(egui::Sense::click()),
                    );

                    if response.clicked() {
                        self.settings_tab = tab;
                    }

                    ui.add_space(4.0);
                }

                ui.add_space(8.0);
            });

            ui.add_space(12.0);

            // Right panel: tab content
            ui.allocate_ui(ui.available_size(), |mut right_ui| {
                right_ui.set_min_width(0.0);
                right_ui.set_max_width(f32::INFINITY);

                match self.settings_tab {
                    SettingsTab::Appearance => self.show_settings_appearance(&mut right_ui, &theme),
                    SettingsTab::Libraries => self.show_settings_libraries(&mut right_ui, &theme),
                    SettingsTab::Audio => self.show_settings_audio(&mut right_ui, &theme),
                    SettingsTab::Midi => self.show_settings_midi(&mut right_ui, &theme),
                }
            });
        });
    }

    fn show_settings_appearance(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        ui.label(
            egui::RichText::new("Tema")
                .strong()
                .color(theme.text_primary),
        );
        ui.add_space(8.0);

        for variant in [
            crate::ui::theme::ThemeVariant::Dark,
            crate::ui::theme::ThemeVariant::Light,
        ] {
            let is_active = theme.variant == variant;
            let response = ui
                .selectable_label(
                    is_active,
                    egui::RichText::new(variant.label()).color(theme.text_primary),
                )
                .on_hover_text(format!("Mudar para {}", variant.label()));
            if response.clicked() {
                self.theme.variant = variant;
                self.theme.apply_to_ctx(ui.ctx());
            }
        }
    }

    fn show_settings_libraries(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        ui.label(
            egui::RichText::new("Pastas indexadas")
                .strong()
                .color(theme.text_primary),
        );
        ui.add_space(8.0);

        let dirs: Vec<PathBuf> = self.library_manager.library_dirs.clone();
        if dirs.is_empty() {
            ui.label(
                egui::RichText::new("Nenhuma pasta indexada")
                    .color(theme.text_secondary),
            );
        } else {
            for dir in &dirs {
                let dir_clone = dir.clone();
                let lib_in_dir = self
                    .library_manager
                    .collection
                    .libraries
                    .iter()
                    .find(|l| l.name == dir.file_name().unwrap_or_default().to_string_lossy());

                let lib_id = lib_in_dir.map(|l| l.id.clone());
                let lib_name = lib_in_dir.map(|l| l.name.clone());
                let has_cover = lib_id
                    .as_ref()
                    .map(|id| self.cover_store.stored_cover_path(id).is_some())
                    .unwrap_or(false);

                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(dir_clone.to_string_lossy().to_string())
                            .color(theme.text_primary)
                            .small(),
                    );

                    if has_cover {
                        ui.colored_label(theme.success, "✓ Capa");
                    } else {
                        ui.colored_label(theme.text_disabled, "Sem capa");
                    }

                    if ui.button("Remover").clicked() {
                        self.library_manager.remove_library_dir(&dir_clone);
                        let _ = self.save_library_state();
                    }
                });

                if let Some(lib_name) = lib_name {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_space(20.0);
                        ui.label(egui::RichText::new("Capa:").small());

                        if ui.button("Selecionar imagem…").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Imagem", &["jpg", "jpeg", "png", "webp"])
                                .pick_file()
                            {
                                let id = lib_id.as_deref().unwrap_or("");
                                let format_hint = self.library_cover_format_hint(id);
                                if let Ok(Some(dest)) =
                                    self.cover_store.register_cover(id, &path, &format_hint, true)
                                {
                                    if let Some(lib) = self
                                        .library_manager
                                        .collection
                                        .libraries
                                        .iter_mut()
                                        .find(|l| l.id == id)
                                    {
                                        lib.cover_path = Some(dest);
                                    }
                                    let _ = self.cover_store.save();
                                    let _ = self.save_library_state();
                                }
                            }
                        }

                        ui.add_space(8.0);
                        if let Some(id) = lib_id.as_deref() {
                            if ui.button("Remover capa").clicked() {
                                let _ = self.cover_store.remove_cover(id);
                                if let Some(lib) = self
                                    .library_manager
                                    .collection
                                    .libraries
                                    .iter_mut()
                                    .find(|l| l.id == id)
                                {
                                    lib.cover_path = None;
                                }
                                let _ = self.cover_store.save();
                                let _ = self.save_library_state();
                            }
                        }
                    });
                    ui.add_space(4.0);
                }
            }
        }

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(8.0);

        if ui.button("Adicionar pasta…").clicked() {
            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                self.start_library_scan(dir.clone());
                self.library_manager.add_library_dir(dir.clone());
                self.register_cover_for_dir(&dir);
                let _ = self.save_library_state();
                let _ = self.cover_store.save();
            }
        }

        if ui.button("Reindexar tudo").clicked() {
            self.notifications
                .info("Reindexando todas as pastas…".to_string());
            for dir in self.library_manager.library_dirs.clone() {
                self.start_library_scan(dir);
            }
        }
    }

    fn show_settings_audio(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        ui.label(
            egui::RichText::new("Dispositivo de áudio")
                .strong()
                .color(theme.text_primary),
        );
        ui.add_space(8.0);

        let host = cpal::default_host();
        if let Some(device) = host.default_output_device() {
            if let Ok(config) = device.default_output_config() {
                ui.label(
                    egui::RichText::new(format!(
                        "Saída: {}",
                        device.name().unwrap_or_default()
                    ))
                    .color(theme.text_secondary),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "Taxa: {} Hz",
                        config.sample_rate().0
                    ))
                    .color(theme.text_secondary),
                );
            }
        }
        ui.add_space(12.0);
        if ui.button("Iniciar áudio").clicked() {
            let _ = self.init_audio();
        }
    }

    fn show_settings_midi(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        ui.label(
            egui::RichText::new("Porta MIDI")
                .strong()
                .color(theme.text_primary),
        );
        ui.add_space(8.0);

        if self.available_midi_ports.is_empty() {
            ui.label(
                egui::RichText::new("Nenhuma porta MIDI disponível")
                    .color(theme.text_secondary),
            );
        } else {
            for port in &self.available_midi_ports {
                let is_selected = self.selected_midi_port.as_deref() == Some(port);
                let response = ui
                    .selectable_label(is_selected, egui::RichText::new(port).color(theme.text_primary))
                    .on_hover_text(format!("Selecionar {}", port));
                if response.clicked() {
                    self.selected_midi_port = Some(port.clone());
                }
            }
        }

        ui.add_space(12.0);
        let can_connect = !self.available_midi_ports.is_empty()
            && self.selected_midi_port.is_some();
        let connect_btn = ui.add_enabled(
            can_connect,
            egui::Button::new("Conectar porta selecionada"),
        );
        if connect_btn.clicked() {
            if let Some(port_name) = &self.selected_midi_port {
                if let Some(idx) = self
                    .available_midi_ports
                    .iter()
                    .position(|p| p == port_name)
                {
                    let _ = self.connect_midi_port(idx);
                }
            }
        }
    }

    /// Carrega as texturas dos cards de formato (sob demanda, uma única vez).
    fn load_format_card_textures(&mut self, ctx: &egui::Context) {
        if self.format_textures_loaded {
            return;
        }

        let assets_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent() // crates/nexus-desktop-app -> crates
            .and_then(|p| p.parent()) // crates -> raiz do workspace (NEXUS Sampler)
            .unwrap()
            .join("assets")
            .join("format_covers");

        let format_images = [
            ("WAV / AIFF / FLAC / OPUS", "audio-formats.png"),
            ("SFZ", "sfz.png"),
            ("Kontakt (NKI/NKM/NCW/NICNT)", "kontakt.png"),
            ("EastWest (EWI)", "eastwest.png"),
            ("Decent Sampler (DSPRESET/DSLIBRARY)", "decent-sampler.png"),
        ];

        for (label, filename) in &format_images {
            if self.format_textures.contains_key(*label) {
                continue;
            }
            let path = assets_dir.join(filename);
            if let Ok(reader) = image::ImageReader::open(&path) {
                if let Ok(img) = reader.decode() {
                    let rgba = img.to_rgba8();
                    let dimensions = rgba.dimensions();
                    let color_image = egui::ColorImage::from_rgba_unmultiplied(
                        [dimensions.0 as usize, dimensions.1 as usize],
                        rgba.as_raw(),
                    );
                    let texture = ctx.load_texture(
                        format!("format_card_{}", label),
                        color_image,
                        egui::TextureOptions::default(),
                    );
                    self.format_textures.insert(label.to_string(), texture);
                } else {
                    eprintln!(
                        "Falha ao decodificar imagem do card de formato: {:?}",
                        path
                    );
                }
            } else {
                eprintln!(
                    "Falha ao abrir imagem do card de formato: {:?}",
                    path
                );
            }
        }

        self.format_textures_loaded = true;
    }

    fn show_search_filters_sidebar(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();

        ui.vertical(|ui| {
            ui.set_min_width(260.0);
            ui.set_max_width(260.0);
            ui.add_space(16.0);

            self.search_filter.show(ui, &theme);

            ui.add_space(16.0);

            // Cards de formato — substituem os antigos botões de rádio
            ui.label(
                egui::RichText::new("Formato de arquivo")
                    .strong()
                    .size(13.0)
                    .color(theme.text_secondary),
            );
            ui.add_space(8.0);

            self.load_format_card_textures(ui.ctx());

            // Cards organizados em uma coluna (uma por linha para caber na sidebar de 260px)
            let card_width = 220.0;
            let card_height = 110.0;
            let spacing = 10.0;

            let filters: Vec<(&str, &str)> = vec![
                ("Todos", "Mostra bibliotecas de todos os formatos"),
                ("WAV / AIFF / FLAC / OPUS", "Bibliotecas de samples em áudio"),
                ("SFZ", "Ecossistema SFZ gratuito e aberto"),
                ("Kontakt (NKI/NKM/NCW/NICNT)", "Instruments Kontakt Native Instruments"),
                ("EastWest (EWI)", "Bibliotecas EastWest Hollywood"),
                ("Decent Sampler (DSPRESET/DSLIBRARY)", "Bibliotecas Decent Sampler"),
            ];

            for (label, desc) in &filters {
                let label_str = (*label).to_string();
                let desc_str = (*desc).to_string();
                let is_active = *self
                    .filter_states
                    .entry(label_str.clone())
                    .or_insert(false);

                let texture = self.format_textures.get(*label);

                let img_size = 70.0;

                // Card container — o Response do Frame cobre o rect do card,
                // que usamos para a área de clique (não available_rect_before_wrap,
                // que retorna o restante da linha e não o rect do card).
                let frame_response = egui::Frame::none()
                    .fill(if is_active {
                        theme.bg_active
                    } else {
                        theme.bg_panel
                    })
                    .stroke(egui::Stroke::new(
                        if is_active {
                            2.0_f32
                        } else {
                            1.0_f32
                        },
                        if is_active {
                            theme.accent
                        } else {
                            theme.border
                        },
                    ))
                    .rounding(8.0)
                    .inner_margin(egui::Margin::same(8.0))
                    .show(ui, |ui| {
                        ui.set_min_size(egui::Vec2::new(card_width, card_height));
                        ui.set_max_size(egui::Vec2::new(card_width, card_height));

                        ui.horizontal(|ui| {
                            // Imagem à esquerda
                            if let Some(tex) = texture {
                                ui.add(
                                    egui::Image::new(tex)
                                        .max_size(egui::Vec2::splat(img_size)),
                                );
                            } else {
                                // Placeholder se imagem não carregou
                                egui::Frame::none()
                                    .fill(theme.bg_surface)
                                    .rounding(6.0)
                                    .inner_margin(egui::Margin::same(12.0))
                                    .show(ui, |ui| {
                                        ui.set_min_size(egui::Vec2::splat(img_size));
                                        ui.label(
                                            egui::RichText::new("📁")
                                                .size(24.0)
                                                .color(theme.text_disabled),
                                        );
                                    });
                            }

                            ui.add_space(10.0);

                            // Texto à direita
                            ui.vertical(|ui| {
                                ui.set_min_width(0.0);
                                ui.add_space(2.0);
                                ui.label(
                                    egui::RichText::new(&label_str)
                                        .strong()
                                        .size(12.0)
                                        .color(theme.text_primary),
                                );
                                ui.add_space(2.0);
                                ui.label(
                                    egui::RichText::new(&desc_str)
                                        .size(10.0)
                                        .color(theme.text_secondary),
                                );
                                ui.add_space(2.0);
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    // Indicador de seleção
                                    if is_active {
                                        ui.label(
                                            egui::RichText::new("●")
                                                .color(theme.accent)
                                                .size(14.0),
                                        );
                                    }
                                    ui.add_space(4.0);
                                },
                            );
                        });
                    });

                let response = ui.interact(
                    frame_response.response.rect,
                    ui.id().with(label_str.clone()),
                    egui::Sense::click(),
                );
                if response.clicked() {
                    // Alternar seleção: desmarcar todos, marcar apenas este.
                    // "Todos" desativa qualquer filtro de formato.
                    for (k, v) in self.filter_states.iter_mut() {
                        *v = k == &label_str;
                    }
                    self.search_filter.filter_format =
                        if label_str == "Todos" {
                            String::new()
                        } else {
                            label_str.clone()
                        };
                }
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }

                ui.add_space(spacing);
            }

            ui.add_space(4.0);
        });
    }

    fn show_sidebar(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(260.0);
        ui.set_max_width(260.0);

        ui.vertical(|ui| {
            ui.heading(
                egui::RichText::new("Instrumento")
                    .strong()
                    .color(self.theme.text_primary),
            );
            ui.separator();

            if let Some(ref def) = self.instrument_view.definition {
                ui.label(
                    egui::RichText::new(&def.name)
                        .strong()
                        .color(self.theme.text_primary),
                );
                if let Some(vendor) = &def.vendor {
                    ui.label(
                        egui::RichText::new(format!("Biblioteca: {}", vendor))
                            .color(self.theme.text_secondary)
                            .small(),
                    );
                }
                if let Some(category) = &def.category {
                    ui.label(
                        egui::RichText::new(format!("Categoria: {}", category))
                            .color(self.theme.text_secondary)
                            .small(),
                    );
                }
                ui.add_space(4.0);
                ui.colored_label(self.theme.success, "● Carregado");
            } else {
                ui.label(
                    egui::RichText::new("Nenhum instrumento")
                        .color(self.theme.text_secondary),
                );
            }

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);

            ui.label(
                egui::RichText::new("Busca")
                    .strong()
                    .color(self.theme.text_primary),
            );
            ui.text_edit_singleline(&mut self.search_filter.query);
            ui.add_space(8.0);

            ui.label(
                egui::RichText::new("Biblioteca")
                    .strong()
                    .color(self.theme.text_primary),
            );

            let selected_format = self.selected_format();
            let instruments: Vec<crate::ui::library::models::BrowserInstrument> = self
                .library_manager
                .collection
                .instruments
                .iter()
                .filter(|inst| {
                    let Some(fmt) = selected_format else { return true };
                    inst.format == fmt || inst.format.contains(fmt)
                })
                .cloned()
                .collect();
            // Capa de cada instrumento = capa da sua biblioteca pai (antes de
            // mover `instruments` para o grid).
            let mut covers: std::collections::HashMap<String, Option<std::path::PathBuf>> =
                std::collections::HashMap::new();
            for inst in &instruments {
                let lib = self
                    .library_manager
                    .collection
                    .libraries
                    .iter()
                    .find(|l| l.id == inst.library_id);
                covers.insert(inst.id.clone(), lib.and_then(|l| l.cover_path.clone()));
            }
            self.library_grid.set_instruments(instruments);
            self.library_grid.set_covers(covers);
            if let Some(id) = self.library_grid.show(ui, &self.theme) {
                if let Some(inst) = self
                    .library_manager
                    .collection
                    .instruments
                    .iter()
                    .find(|i| i.id == id)
                {
                    let path = inst.file_path.clone();
                    self.load_instrument_async(path);
                    self.favorites_recents.add_recent(id);
                }
            }

            ui.add_space(8.0);

            if !self.favorites_recents.favorites.is_empty() {
                ui.label(
                    egui::RichText::new("Favoritos")
                        .strong()
                        .color(self.theme.text_primary),
                );
                for fav in &self.favorites_recents.favorites {
                    ui.label(fav);
                }
                ui.add_space(4.0);
            }
        });
    }

    fn show_header_strip(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if let Some(ref def) = self.instrument_view.definition {
                ui.label(
                    egui::RichText::new(&def.name)
                        .strong()
                        .size(16.0)
                        .color(self.theme.text_primary),
                );
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(format!(
                        "{} - {}",
                        def.vendor.clone().unwrap_or_default(),
                        def.category.clone().unwrap_or_default()
                    ))
                    .color(self.theme.text_secondary)
                    .small(),
                );
            } else {
                ui.label(
                    egui::RichText::new("Nenhum instrumento carregado")
                        .color(self.theme.text_secondary),
                );
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("⚙️").clicked() {
                    self.settings_open = true;
                }
                ui.add_space(4.0);
                if ui.button("☰").clicked() {
                    self.sidebar_open = !self.sidebar_open;
                }
            });
        });
    }

    fn show_main_content(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.set_min_height(0.0);
            ui.set_max_height(f32::INFINITY);
            self.show_performance_area(ui);
            ui.separator();
            ui.add_space(8.0);

            self.sound_panel.show(ui, &self.theme);
        });
    }

    fn show_performance_area(&mut self, ui: &mut egui::Ui) {
        ui.set_min_height(200.0);
        ui.set_max_height(f32::INFINITY);

        egui::Frame::none()
            .fill(self.theme.bg_panel)
            .stroke(egui::Stroke::new(1.0, self.theme.border))
            .rounding(10.0)
            .inner_margin(egui::Margin::same(16.0))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    if let Some(ref def) = self.instrument_view.definition {
                        ui.label(
                            egui::RichText::new(&def.name)
                                .strong()
                                .size(20.0)
                                .color(self.theme.text_primary),
                        );
                        ui.add_space(4.0);

                        if let Some(id) = self.loaded_instrument_id {
                            self.articulation_view
                                .show(ui, &self.theme, &self.loader.engine(), id);
                        } else {
                            ui.label(
                                egui::RichText::new("Nenhum instrumento carregado")
                                    .color(self.theme.text_secondary),
                            );
                        }
                    } else {
                        ui.label(
                            egui::RichText::new("Arraste um instrumento ou escolha na biblioteca")
                                .color(self.theme.text_secondary),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(
                                "Formatos suportados: WAV, AIFF, FLAC, SFZ, DS Preset, NKI, EWI, OPUS",
                            )
                            .color(self.theme.text_disabled)
                            .small(),
                        );
                    }
                });
            });
    }

    fn show_keyboard_bar(&mut self, ui: &mut egui::Ui) {
        ui.set_min_height(96.0);
        ui.set_max_height(96.0);

        let id = match self.loaded_instrument_id {
            Some(id) => id,
            None => {
                ui.vertical_centered(|ui| {
                    ui.add_space(20.0);
                    ui.label(
                        egui::RichText::new("Carregue um instrumento para tocar")
                            .color(self.theme.text_secondary),
                    );
                });
                return;
            }
        };
        let clicked_notes = self
            .midi_keyboard
            .show(ui, &self.theme, &self.loader.engine(), id);
        for (note, pressed) in clicked_notes {
            if pressed {
                self.midi_note_on(note, 100, 0);
            } else {
                self.midi_note_off(note, 0);
            }
        }
    }

    fn show_empty_state(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();

        ui.vertical_centered(|ui| {
            ui.add_space(60.0);

            ui.painter().text(
                ui.cursor().center(),
                egui::Align2::CENTER_CENTER,
                "♪",
                egui::FontId::proportional(48.0),
                theme.text_secondary,
            );

            ui.add_space(24.0);

            ui.label(
                egui::RichText::new("Nenhum instrumento carregado")
                    .strong()
                    .size(20.0)
                    .color(theme.text_primary),
            );

            ui.add_space(8.0);

            ui.label(
                egui::RichText::new("Adicione uma biblioteca na aba Biblioteca e clique em um instrumento para tocar")
                    .color(theme.text_secondary),
            );
        });
    }

    fn show_play_tab(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();

        if self.instrument_view.definition.is_some() {
            ui.horizontal(|ui| {
                if ui.button("◀ Voltar").clicked() {
                    self.selected_instrument_id = None;
                    self.instrument_view.clear();
                }
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Instrumento")
                        .strong()
                        .size(16.0)
                        .color(theme.text_primary),
                );
            });
            ui.add_space(12.0);
            self.show_instrument_screen(ui);
            return;
        }

        let selected_format = self.selected_format();
        let playable: Vec<(String, String, String, bool)> = self
            .library_manager
            .collection
            .instruments
            .iter()
            .filter(|i| {
                matches!(
                    i.format.as_str(),
                    "WAV" | "AIFF" | "AIF" | "FLAC" | "SFZ" | "DSPRESET" |
                    "NKI" | "NKM" | "NKC" | "NKX" | "NCW" | "NICNT" |
                    "EWI" | "OPUS"
                ) && {
                    let Some(fmt) = selected_format else { return true };
                    i.format == fmt || i.format.contains(fmt)
                }
            })
            .map(|i| {
                (
                    i.id.clone(),
                    i.name.clone(),
                    i.format.clone(),
                    self.selected_instrument_id.as_ref() == Some(&i.id),
                )
            })
            .collect();

        if playable.is_empty() {
            self.show_empty_state(ui);
            return;
        }

        let available_width = ui.available_width();
        let card_w = 160.0;
        let card_h = 200.0;
        let spacing = 16.0;
        let min_cols = 2;
        let max_cols = 6;
        let cols = (available_width / (card_w + spacing)).floor() as usize;
        let cols = cols.clamp(min_cols, max_cols);

        egui::Grid::new("play_instrument_grid")
            .num_columns(cols)
            .spacing([spacing, spacing])
            .show(ui, |ui| {
                for (id, name, format, is_selected) in &playable {
                    egui::Frame::none()
                        .fill(if *is_selected {
                            theme.bg_active
                        } else {
                            theme.bg_panel
                        })
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            if *is_selected {
                                theme.accent
                            } else {
                                theme.border
                            },
                        ))
                        .rounding(10.0)
                        .inner_margin(egui::Margin::same(10.0))
                        .show(ui, |ui| {
                            ui.set_min_size(egui::Vec2::new(card_w, card_h));
                            ui.vertical_centered(|ui| {
                                let center_size = 72.0;
                                let cover_rect = egui::Rect::from_center_size(
                                    egui::pos2(ui.cursor().min.x + center_size / 2.0, ui.cursor().min.y + center_size / 2.0),
                                    egui::Vec2::splat(center_size),
                                );
                                ui.painter().rect_filled(cover_rect, 8.0, theme.bg_surface);
                                ui.painter().rect_stroke(
                                    cover_rect,
                                    8.0,
                                    egui::Stroke::new(1.0_f32, theme.border),
                                );
                                let icon = match format.as_str() {
                                    "SFZ" => "SFZ",
                                    "NKI" | "NKM" | "NKC" | "NKX" | "NCW" | "NICNT" => "K",
                                    "EWI" | "OPUS" => "EW",
                                    "DSPRESET" | "DSLIBRARY" => "DS",
                                    _ => "S",
                                };
                                ui.painter().text(
                                    cover_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    icon,
                                    egui::FontId::proportional(18.0),
                                    theme.text_secondary,
                                );

                                ui.add_space(10.0);

                                ui.label(
                                    egui::RichText::new(name)
                                        .strong()
                                        .size(14.0)
                                        .color(theme.text_primary),
                                );

                                ui.add_space(4.0);

                                ui.label(
                                    egui::RichText::new(format)
                                        .size(11.0)
                                        .color(theme.text_disabled),
                                );
                            });
                        });

                    let card_rect = ui.available_rect_before_wrap();
                    let response = ui.interact(
                        card_rect,
                        ui.id().with("inst_card"),
                        egui::Sense::click(),
                    );
                    if response.clicked() {
                        self.selected_instrument_id = Some(id.clone());
                        self.load_instrument_by_id(id);
                    }
                    ui.end_row();
                }
            });
    }

    fn show_biblioteca_tab(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        let ctx = ui.ctx();

        // Header com título, botão Adicionar e botão Voltar (quando não está na tela principal)
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Biblioteca")
                    .strong()
                    .size(20.0)
                    .color(theme.text_primary),
            );

            // Botão Voltar no canto superior direito (só aparece quando não está na tela de provedores)
            if !matches!(self.biblioteca_view.state, BibliotecaViewState::Providers) {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("◀ Voltar").clicked() {
                        self.biblioteca_view.back();
                    }
                });
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(8.0);
                if ui.button("+ Adicionar biblioteca").clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.start_library_scan(dir.clone());
                        self.library_manager.add_library_dir(dir.clone());
                        self.register_cover_for_dir(&dir);
                        let _ = self.save_library_state();
                        let _ = self.cover_store.save();
                    }
                }
            });
        });
        ui.add_space(12.0);

        let estado = self.biblioteca_view.state.clone();
        match estado {
            BibliotecaViewState::Providers => {
                self.show_providers_screen(ui, &theme);
            }
            BibliotecaViewState::Libraries(format_label) => {
                self.show_libraries_by_format_screen(ui, &theme, &format_label);
            }
            BibliotecaViewState::Instruments(library_id) => {
                self.show_library_instruments_screen(ui, &theme, &library_id);
            }
        }
    }

    /// Tela principal: cards de provedores de formato com imagens, com rolagem vertical.
    fn show_providers_screen(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        ui.label(
            egui::RichText::new("Provedores de Formato")
                .strong()
                .size(16.0)
                .color(theme.text_primary),
        );
        ui.add_space(8.0);

        // Rolagem vertical para a lista de provedores
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_min_width(ui.available_width());

                    let filters: Vec<(&str, &str, &str)> = vec![
                        ("Kontakt", "NKI / NKM / NKX / NKC / NICNT", "kontakt.png"),
                        ("SFZ", "Ecossistema SFZ gratuito e aberto", "sfz.png"),
                        ("Decent Sampler", "DSPRESET / DSLIBRARY", "decent-sampler.png"),
                        ("EastWest", "EWI / OPUS", "eastwest.png"),
                        ("Áudio", "WAV / AIFF / FLAC / OPUS", "audio-formats.png"),
                    ];

                    let card_width = ui.available_width().clamp(240.0, 400.0);
                    let card_height = 120.0;

                    for (label, desc, filename) in &filters {
                        let label_str = (*label).to_string();
                        let is_active = matches!(
                            &self.biblioteca_view.state,
                            BibliotecaViewState::Libraries(f) if f.as_str() == label_str
                        );

                        let texture = self.format_textures.get(*label);

                        let img_size = 56.0;

                        let frame_response = egui::Frame::none()
                            .fill(if is_active {
                                theme.bg_active
                            } else {
                                theme.bg_panel
                            })
                            .stroke(egui::Stroke::new(
                                if is_active { 2.0 } else { 1.0 },
                                if is_active {
                                    theme.accent
                                } else {
                                    theme.border
                                },
                            ))
                            .rounding(10.0)
                            .inner_margin(egui::Margin::same(12.0))
                            .show(ui, |ui| {
                                ui.set_min_size(egui::Vec2::new(card_width, card_height));
                                ui.set_max_size(egui::Vec2::new(card_width, card_height));

                                ui.horizontal(|ui| {
                                    if let Some(tex) = texture {
                                        ui.add(
                                            egui::Image::new(tex)
                                                .max_size(egui::Vec2::splat(img_size)),
                                        );
                                    } else {
                                        egui::Frame::none()
                                            .fill(theme.bg_surface)
                                            .rounding(6.0)
                                            .inner_margin(egui::Margin::same(12.0))
                                            .show(ui, |ui| {
                                                ui.set_min_size(egui::Vec2::splat(img_size));
                                                ui.label(
                                                    egui::RichText::new("📁")
                                                        .size(24.0)
                                                        .color(theme.text_disabled),
                                                );
                                            });
                                    }

                                    ui.add_space(12.0);

                                    ui.vertical(|ui| {
                                        ui.set_min_width(0.0);
                                        ui.add_space(4.0);
                                        ui.label(
                                            egui::RichText::new(&label_str)
                                                .strong()
                                                .size(14.0)
                                                .color(theme.text_primary),
                                        );
                                        ui.add_space(2.0);
                                        ui.label(
                                            egui::RichText::new((*desc))
                                                .size(10.0)
                                                .color(theme.text_secondary),
                                        );
                                        ui.add_space(4.0);
                                    });

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if is_active {
                                                ui.label(
                                                    egui::RichText::new("▶")
                                                        .color(theme.accent)
                                                        .size(16.0),
                                                );
                                            }
                                            ui.add_space(4.0);
                                        },
                                    );
                                });
                            });

                        let response = ui.interact(
                            frame_response.response.rect,
                            ui.id().with(label_str.clone()),
                            egui::Sense::click(),
                        );
                        if response.clicked() {
                            self.biblioteca_view.select_provider(label_str);
                        }
                        if response.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }

                        ui.add_space(12.0);
                    }
                });
            });

        if self.library_manager.collection.libraries.is_empty() {
            ui.add_space(16.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new("Nenhuma biblioteca cadastrada")
                        .color(theme.text_secondary),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("Clique em \"+ Adicionar biblioteca\" para começar")
                        .color(theme.text_disabled)
                        .small(),
                );
            });
        }
    }

    /// Tela de bibliotecas de um formato específico, com rolagem vertical.
    fn show_libraries_by_format_screen(
        &mut self,
        ui: &mut egui::Ui,
        theme: &Theme,
        format_label: &str,
    ) {
        ui.label(
            egui::RichText::new(format!("Bibliotecas — {}", format_label))
                .strong()
                .size(16.0)
                .color(theme.text_primary),
        );
        ui.add_space(8.0);

        // Busca por nome de biblioteca
        ui.label(
            egui::RichText::new("Buscar bibliotecas")
                .strong()
                .size(12.0)
                .color(theme.text_secondary),
        );
        ui.add_space(4.0);
        ui.text_edit_singleline(&mut self.search_filter.query);
        ui.add_space(12.0);

        // Coletar bibliotecas que tenham ao menos um instrumento neste formato
        let libraries: Vec<(String, String, Option<PathBuf>, usize, Vec<String>)> = self
            .library_manager
            .collection
            .libraries
            .iter()
            .filter(|lib| {
                if !self.search_filter.query.is_empty()
                    && !lib.name.to_lowercase().contains(&self.search_filter.query.to_lowercase())
                {
                    return false;
                }
                // Verificar se a biblioteca tem instrumentos deste formato
                let mut has_format = false;
                for inst_id in &lib.instrument_ids {
                    if let Some(inst) = self
                        .library_manager
                        .collection
                        .instruments
                        .iter()
                        .find(|i| i.id == *inst_id)
                    {
                        if Self::format_matches(inst.format.as_str(), format_label) {
                            has_format = true;
                            break;
                        }
                    }
                }
                has_format
            })
            .map(|lib| {
                let inst_count = lib
                    .instrument_ids
                    .iter()
                    .filter(|inst_id| {
                        self.library_manager
                            .collection
                            .instruments
                            .iter()
                            .any(|i| i.id == **inst_id && Self::format_matches(&i.format, format_label))
                    })
                    .count();
                let formats: Vec<String> = lib
                    .instrument_ids
                    .iter()
                    .filter_map(|inst_id| {
                        self.library_manager
                            .collection
                            .instruments
                            .iter()
                            .find(|i| i.id == *inst_id)
                            .map(|i| i.format.clone())
                    })
                    .collect();

                (
                    lib.id.clone(),
                    lib.name.clone(),
                    lib.cover_path.clone(),
                    inst_count,
                    formats,
                )
            })
            .collect();

        if libraries.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                ui.painter().text(
                    ui.cursor().center(),
                    egui::Align2::CENTER_CENTER,
                    "📭",
                    egui::FontId::proportional(48.0),
                    theme.text_secondary,
                );
                ui.add_space(24.0);
                ui.label(
                    egui::RichText::new("Nenhuma biblioteca encontrada")
                        .strong()
                        .size(18.0)
                        .color(theme.text_primary),
                );
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(format!(
                        "Nenhuma biblioteca de {} foi cadastrada ainda.",
                        format_label
                    ))
                    .color(theme.text_secondary),
                );
            });
            return;
        }

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_min_width(ui.available_width());

                    for (lib_id, lib_name, cover_path, inst_count, formats) in &libraries {
                        let primary_format = formats.first().map(|f| f.as_str()).unwrap_or("");

                        let card_width = ui.available_width().clamp(260.0, 400.0);
                        let card_height = 100.0;

                        let is_selected = self
                            .biblioteca_view
                            .selected_instrument_id
                            .as_ref()
                            .map_or(false, |_| false);

                        let frame_response = egui::Frame::none()
                            .fill(theme.bg_panel)
                            .stroke(egui::Stroke::new(1.0, theme.border))
                            .rounding(10.0)
                            .inner_margin(egui::Margin::same(12.0))
                            .show(ui, |ui| {
                                ui.set_min_size(egui::Vec2::new(card_width, card_height));
                                ui.set_max_size(egui::Vec2::new(card_width, card_height));

                                ui.horizontal(|ui| {
                                    // Capa da biblioteca
                                    let center_size = 64.0;
                                    let cover_rect =
                                        egui::Rect::from_center_size(
                                            egui::pos2(
                                                ui.cursor().min.x + center_size / 2.0,
                                                ui.cursor().min.y + center_size / 2.0,
                                            ),
                                            egui::Vec2::splat(center_size),
                                        );
                                    ui.painter()
                                        .rect_filled(cover_rect, 8.0, theme.bg_surface);
                                    ui.painter().rect_stroke(
                                        cover_rect,
                                        8.0,
                                        egui::Stroke::new(1.0, theme.border),
                                    );

                                    let effective_cover: Option<PathBuf> = cover_path
                                        .as_ref()
                                        .and_then(|p| {
                                            if p.exists() {
                                                Some(p.clone())
                                            } else {
                                                None
                                            }
                                        })
                                        .or_else(|| {
                                            self.cover_store
                                                .stored_cover_path(lib_id)
                                        });

                                    if let Some(path) = effective_cover {
                                        if let Some(tex) =
                                            self.library_cover_cache.get(ui.ctx(), &path)
                                        {
                                            ui.painter().image(
                                                tex.id(),
                                                cover_rect.shrink(4.0),
                                                egui::Rect::from_min_max(
                                                    egui::pos2(0.0, 0.0),
                                                    egui::pos2(1.0, 1.0),
                                                ),
                                                egui::Color32::WHITE,
                                            );
                                        } else {
                                            ui.painter().text(
                                                cover_rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                "📁",
                                                egui::FontId::proportional(24.0),
                                                theme.text_secondary,
                                            );
                                        }
                                    } else {
                                        ui.painter().text(
                                            cover_rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            "♪",
                                            egui::FontId::proportional(24.0),
                                            theme.text_secondary,
                                        );
                                    }

                                    ui.add_space(12.0);

                                    ui.vertical(|ui| {
                                        ui.set_min_width(0.0);
                                        ui.add_space(4.0);
                                        ui.label(
                                            egui::RichText::new(lib_name)
                                                .strong()
                                                .size(14.0)
                                                .color(theme.text_primary),
                                        );
                                        ui.add_space(2.0);
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{} instrumento(s)",
                                                inst_count
                                            ))
                                            .size(11.0)
                                            .color(theme.text_secondary),
                                        );
                                        ui.add_space(2.0);
                                        if !primary_format.is_empty() {
                                            ui.label(
                                                egui::RichText::new(primary_format)
                                                    .size(9.0)
                                                    .color(theme.text_disabled),
                                            );
                                        }
                                        ui.add_space(4.0);
                                    });

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                egui::RichText::new("▶")
                                                    .color(theme.accent)
                                                    .size(14.0),
                                            );
                                            ui.add_space(4.0);
                                        },
                                    );
                                });
                            });

                        let response = ui.interact(
                            frame_response.response.rect,
                            ui.id().with(lib_id),
                            egui::Sense::click(),
                        );
                        if response.clicked() {
                            self.biblioteca_view.select_library(lib_id.clone());
                        }
                        if response.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }

                        ui.add_space(10.0);
                    }
                });
            });
    }

    /// Tela de instrumentos de uma biblioteca específica, com rolagem vertical.
    fn show_library_instruments_screen(
        &mut self,
        ui: &mut egui::Ui,
        theme: &Theme,
        library_id: &str,
    ) {
        // Dados da biblioteca
        let lib_data = self
            .library_manager
            .collection
            .libraries
            .iter()
            .find(|l| l.id == library_id)
            .cloned();

        if let Some(lib) = &lib_data {
            ui.label(
                egui::RichText::new(&lib.name)
                    .strong()
                    .size(18.0)
                    .color(theme.text_primary),
            );
            ui.add_space(4.0);

            let creator_name = self
                .library_manager
                .collection
                .creators
                .iter()
                .find(|c| c.id == lib.creator_id)
                .map(|c| c.name.as_str())
                .unwrap_or("Desconhecido");
            ui.label(
                egui::RichText::new(format!("Fabricante: {}", creator_name))
                    .size(12.0)
                    .color(theme.text_secondary),
            );
            ui.add_space(12.0);

            // Busca de instrumentos
            ui.label(
                egui::RichText::new("Buscar instrumentos")
                    .strong()
                    .size(12.0)
                    .color(theme.text_secondary),
            );
            ui.add_space(4.0);
            ui.text_edit_singleline(&mut self.search_filter.query);
            ui.add_space(12.0);

            let lib_instruments: Vec<crate::ui::library::models::BrowserInstrument> = self
                .library_manager
                .collection
                .instruments
                .iter()
                .filter(|i| i.library_id == library_id)
                .filter(|inst| {
                    if self.search_filter.query.is_empty() {
                        true
                    } else {
                        inst.name
                            .to_lowercase()
                            .contains(&self.search_filter.query.to_lowercase())
                    }
                })
                .cloned()
                .collect();

            if lib_instruments.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(40.0);
                    ui.label(
                        egui::RichText::new("Nenhum instrumento encontrado")
                            .color(theme.text_secondary),
                    );
                });
                return;
            }

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_min_width(ui.available_width());

                        let card_width = ui.available_width().clamp(240.0, 400.0);
                        let card_height = 80.0;

                        let selected_inst_id =
                            self.biblioteca_view.selected_instrument_id.clone();

                        for inst in &lib_instruments {
                            let is_selected =
                                selected_inst_id.as_deref() == Some(inst.id.as_str());

                            let frame_response = egui::Frame::none()
                                .fill(if is_selected {
                                    theme.bg_active
                                } else {
                                    theme.bg_panel
                                })
                                .stroke(egui::Stroke::new(
                                    1.0,
                                    if is_selected {
                                        theme.accent
                                    } else {
                                        theme.border
                                    },
                                ))
                                .rounding(8.0)
                                .inner_margin(egui::Margin::same(10.0))
                                .show(ui, |ui| {
                                    ui.set_min_size(egui::Vec2::new(card_width, card_height));
                                    ui.set_max_size(egui::Vec2::new(
                                        card_width,
                                        card_height,
                                    ));

                                    ui.horizontal(|ui| {
                                        // Ícone de formato
                                        let center_size = 48.0;
                                        let cover_rect =
                                            egui::Rect::from_center_size(
                                                egui::pos2(
                                                    ui.cursor().min.x
                                                        + center_size
                                                        / 2.0,
                                                    ui.cursor().min.y
                                                        + center_size
                                                        / 2.0,
                                                ),
                                                egui::Vec2::splat(center_size),
                                            );
                                        ui.painter()
                                            .rect_filled(cover_rect, 6.0, theme.bg_surface);
                                        ui.painter().rect_stroke(
                                            cover_rect,
                                            6.0,
                                            egui::Stroke::new(1.0, theme.border),
                                        );
                                        let icon = match inst.format.as_str() {
                                            "SFZ" => "SFZ",
                                            "NKI" | "NKM" | "NKC" | "NKX" | "NCW"
                                            | "NICNT" => "K",
                                            "EWI" | "OPUS" => "EW",
                                            "DSPRESET" | "DSLIBRARY" => "DS",
                                            _ => "S",
                                        };
                                        ui.painter().text(
                                            cover_rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            icon,
                                            egui::FontId::proportional(16.0),
                                            theme.text_secondary,
                                        );

                                        ui.add_space(12.0);

                                        ui.vertical(|ui| {
                                            ui.set_min_width(0.0);
                                            ui.add_space(4.0);
                                            ui.label(
                                                egui::RichText::new(&inst.name)
                                                    .strong()
                                                    .size(13.0)
                                                    .color(theme.text_primary),
                                            );
                                            ui.add_space(2.0);
                                            ui.label(
                                                egui::RichText::new(&inst.format)
                                                    .size(10.0)
                                                    .color(theme.text_secondary),
                                            );
                                            ui.add_space(4.0);
                                        });

                                        ui.with_layout(
                                            egui::Layout::right_to_left(
                                                egui::Align::Center,
                                            ),
                                            |ui| {
                                                if is_selected {
                                                    ui.label(
                                                        egui::RichText::new("●")
                                                            .color(theme.accent)
                                                            .size(14.0),
                                                    );
                                                }
                                                ui.add_space(4.0);
                                            },
                                        );
                                    });
                                });

                            let response = ui.interact(
                                frame_response.response.rect,
                                ui.id().with(&inst.id),
                                egui::Sense::click(),
                            );
                            if response.clicked() {
                                self.biblioteca_view
                                    .selected_instrument_id = Some(inst.id.clone());
                                self.selected_instrument_id = Some(inst.id.clone());
                                self.load_instrument_by_id(&inst.id);
                            }
                            if response.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }

                            ui.add_space(8.0);
                        }
                    });
                });
        }
    }

    /// Verifica se o formato de um instrumento corresponde ao label do provedor.
    fn format_matches(inst_format: &str, provider_label: &str) -> bool {
        match provider_label {
            "Kontakt" => {
                matches!(
                    inst_format,
                    "NKI" | "NKM" | "NKX" | "NKC" | "NICNT"
                )
            }
            "SFZ" => inst_format == "SFZ",
            "Decent Sampler" => {
                matches!(inst_format, "DSPRESET" | "DSLIBRARY")
            }
            "EastWest" => matches!(inst_format, "EWI" | "OPUS"),
            "Áudio" => {
                matches!(
                    inst_format,
                    "WAV" | "AIFF" | "AIF" | "FLAC" | "OPUS"
                )
            }
            _ => false,
        }
    }
}
impl Default for DesktopApp {
    fn default() -> Self {
        Self::new()
    }
}

impl eframe::App for DesktopApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        // Poll async loader
        self.poll_loader();

        // Background library scan (triggered by the "+" button)
        for msg in self.library_scan_service.poll() {
            match msg {
                ScanMessage::Progress { dir, files_found } => {
                    let _ = (dir, files_found);
                }
                ScanMessage::Completed {
                    dir,
                    instrument_paths,
                    cover,
                } => {
                    // Determine format hint from instruments for cover storage subdirectory.
                    let format_hint = instrument_paths
                        .iter()
                        .find_map(|p| {
                            p.extension()
                                .and_then(|e| e.to_str())
                                .map(|e| e.to_lowercase())
                        })
                        .map(|ext| match ext.as_str() {
                            "nki" | "nkm" | "nkx" | "nkc" | "nicnt" => "kontakt",
                            "ewi" => "eastwest",
                            "dspreset" | "dslibrary" => "decent_sampler",
                            "sfz" => "sfz",
                            _ => "audio",
                        })
                        .unwrap_or("audio");

                    // Copy cover to managed directory and register in manifest.
                    let managed_cover = if let Some(cover_path) = &cover {
                        let lib_name = dir
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("Biblioteca")
                            .to_string();
                        let lib_id = format!("lib_{}", crate::ui::services::library_manager::hash_str(&dir.to_string_lossy().to_string()));
                        self.cover_store
                            .register_cover(&lib_id, cover_path, &format_hint, false)
                            .ok()
                            .flatten()
                    } else {
                        None
                    };

                    let effective_cover = managed_cover.as_ref().or(cover.as_ref());

                    let added = self
                        .library_manager
                        .register_library(&dir, effective_cover.cloned(), instrument_paths);
                    if added > 0 {
                        let _ = self.save_library_state();
                        let _ = self.cover_store.save();
                        let name = dir
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("Biblioteca")
                            .to_string();
                        self.notifications
                            .success(format!("Biblioteca adicionada: {}", name));
                    } else {
                        self.notifications
                            .warning("Nenhum arquivo compatível encontrado".to_string());
                    }
                }
                ScanMessage::Failed { dir, error } => {
                    self.scan_error = Some(error.clone());
                    self.notifications.error(format!(
                        "Falha ao varrer {}: {}",
                        dir.display(),
                        error
                    ));
                }
            }
        }

        // Apply theme to egui context
        self.theme.apply_to_ctx(ctx);

        // Handle drag-and-dropped files
        let dropped_files: Vec<std::path::PathBuf> = ctx
            .input(|i| i.raw.dropped_files.clone())
            .into_iter()
            .filter_map(|f| f.path)
            .collect();
        for path in dropped_files {
            if self.loader.is_loading() {
                self.notifications
                    .warning("Já há um carregamento em andamento".to_string());
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            let supported = matches!(
                ext.as_str(),
                "wav"
                    | "aiff"
                    | "aif"
                    | "flac"
                    | "sfz"
                    | "dspreset"
                    | "nki"
                    | "nkm"
                    | "ncw"
                    | "nicnt"
                    | "ewi"
                    | "opus"
            );
            if supported {
                self.load_instrument_async(path.clone());
                self.notifications
                    .info(format!("Carregando: {}", path.display()));
            } else {
                self.notifications
                    .error(format!("Formato não suportado: {}", path.display()));
            }
        }

        // ── Top header bar (56px): logo left + centered tabs ──
        egui::TopBottomPanel::top("header_bar").show(ctx, |ui| {
            ui.set_min_height(56.0);
            ui.set_max_height(56.0);
            ui.vertical_centered(|ui| {
                ui.horizontal(|ui| {
                    // NEXUS logo
                    ui.heading(
                        egui::RichText::new("NEXUS")
                            .strong()
                            .size(20.0)
                            .color(self.theme.accent),
                    );
                    ui.add_space(24.0);

                    // Tabs centered with active underline
                    self.navigation.show_tab_bar(ui, &self.theme);
                });
            });
        });

        // ── Bottom keyboard bar (only when an instrument is loaded) ──
        if self.instrument_view.definition.is_some() {
            egui::TopBottomPanel::bottom("keyboard_bar").show(ctx, |ui| {
                ui.set_min_height(96.0);
                ui.set_max_height(96.0);
                self.show_keyboard_bar(ui);
            });
        }

        // ── Left side panel (260 px): search + filters ──
        egui::SidePanel::left("sidebar")
            .default_width(260.0)
            .resizable(false)
            .show(ctx, |ui| {
                self.show_search_filters_sidebar(ui);
            });

        // ── Central panel: all tab content, full available width ──
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.set_min_height(0.0);
            ui.set_max_height(f32::INFINITY);

            match self.navigation.active_tab {
                AppTab::Play => self.show_play_tab(ui),
                AppTab::Biblioteca => self.show_biblioteca_tab(ui),
            }
        });

        // ── Gear icon (fixed bottom-right, outside CentralPanel closure to avoid borrow conflicts) ──
        let gear_size = 28.0;
        let screen_rect = ctx.available_rect();
        let gear_pos = egui::pos2(
            screen_rect.right() - gear_size - 12.0,
            screen_rect.bottom() - gear_size - 12.0,
        );
        let gear_rect = egui::Rect::from_min_size(gear_pos, egui::Vec2::splat(gear_size));
        self.gear_rect = Some(gear_rect);

        // Detect hover / click via input (no borrow conflict)
        let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
        let is_hovered = pointer_pos.map_or(false, |p| gear_rect.contains(p));
        let is_clicked = ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Primary))
            && is_hovered;

        if is_hovered {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if is_clicked {
            self.settings_open = true;
        }

        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("settings_gear"),
        ))
        .text(
            gear_rect.center(),
            egui::Align2::CENTER_CENTER,
            "⚙",
            egui::FontId::proportional(20.0),
            self.theme.text_secondary,
        );

        // ── Settings window ──
        if self.settings_open {
            let mut settings_open = self.settings_open;
            let screen_rect = ctx.available_rect();
            let win_size = egui::Vec2::new(640.0, 420.0);
            let win_pos = egui::pos2(
                (screen_rect.width() - win_size.x) / 2.0,
                (screen_rect.height() - win_size.y) / 2.0,
            );
            egui::Window::new("Configurações")
                .open(&mut settings_open)
                .fixed_size(win_size)
                .default_pos(win_pos)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    self.show_settings_window(ui);
                });
            self.settings_open = settings_open;
        }

        // Notifications (bottom-right, above gear button to avoid overlap)
        let screen_rect = ctx.available_rect();
        let notify_pos = egui::pos2(screen_rect.right() - 320.0, screen_rect.bottom() - 280.0);
        let notifications = &mut self.notifications;
        let theme_ref = &self.theme;
        egui::Area::new(egui::Id::new("notifications"))
            .fixed_pos(notify_pos)
            .show(ctx, |ui| {
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    notifications.show(ui, theme_ref);
                });
            });

        // Request repaint for audio metering and keyboard visual updates
        ctx.request_repaint_after(std::time::Duration::from_millis(30));
    }
}


