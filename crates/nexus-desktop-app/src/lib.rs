//! Desktop application for NEXUS Sampler.
//!
//! egui-based UI with CPAL audio backend, native file dialog (rfd),
//! and real MIDI input (midir). All audio thread communication uses
//! lock-free channels to avoid blocking the real-time thread.
//!
//! Phase 2.4.10: Professional UI with Kontakt-like layout:
//! - Header bar (top, 40px): NEXUS logo, menus, CPU/RAM/Vozes
//! - Left sidebar (280px, collapsible): Instrumento, Busca, Biblioteca grid
//! - Main center area: Instrumento, Área de performance, Painel de som
//! - Bottom keyboard bar (96px): Teclado MIDI com keyswitches coloridos

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::Sender;
use egui::Context;
use nexus_audio_engine::AudioEngine;
use nexus_core::MidiMessage;
use nexus_midi_engine::MidiEngine;
use nexus_sample_engine::{AudioCommand, MemoryBudget, SampleEngine};
use nexus_settings::Settings;
use rfd::FileDialog;
use std::path::PathBuf;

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
    instrument_loader::InstrumentLoaderService,
    library_manager::LibraryManager,
    library_scan::{LibraryScanService, ScanMessage},
    notifications::NotificationManager,
    persistence::PersistenceManager,
};
use crate::ui::theme::Theme;

/// Desktop application with real-time audio and MIDI.
pub struct DesktopApp {
    // Audio / MIDI (existing)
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

    // Sidebar (collapsible)
    sidebar_open: bool,

    // Biblioteca / scan state
    library_scan_service: LibraryScanService,
    scan_error: Option<String>,

    // Instrument selected to play (Play tab)
    selected_instrument_id: Option<String>,

    // Library selected in Biblioteca tab (card navigation)
    selected_library_id: Option<String>,

    // Main tab components
    instrument_view: InstrumentView,
    articulation_view: ArticulationView,
    parameter_panel: ParameterPanel,
    midi_visualizer: MidiVisualizer,
    key_switch_visualizer: KeySwitchVisualizer,
    midi_keyboard: MidiKeyboard,

    // Sound panel
    sound_panel: SoundPanel,

    // Library grid in sidebar
    library_grid: LibraryGrid,

    // Library tab state (preserved for compatibility)
    search_filter: crate::ui::library::search_filter::SearchFilter,
    favorites_recents: crate::ui::library::favorites::FavoritesRecents,
    manage_dialog: crate::ui::library::manage_dialog::ManageDialog,

    // Settings window
    settings_open: bool,
    settings_tab: SettingsTab,

    // Gear button rect (for positioning settings icon)
    gear_rect: Option<egui::Rect>,

    // Filter states (sidebar)
    filter_states: std::collections::HashMap<String, bool>,

    // Cover cache for library cards
    library_cover_cache: crate::ui::shared::cover::CoverCache,

    // Cover downloader (baixar capas da internet)
    cover_downloader: crate::ui::services::cover_downloader::CoverDownloader,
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

impl DesktopApp {
    pub fn new() -> Self {
        let config_dir = std::env::temp_dir().join("nexus-sampler");
        let persistence = PersistenceManager::new(config_dir.clone());

        // Load saved state if available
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

            // Library selected in Biblioteca tab (card navigation)
            selected_library_id: None,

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
        };

        // Restore persisted libraries (folders + scanned instruments)
        for dir in &app_state.library_dirs {
            app.library_manager.add_library_dir(dir.clone());
        }
        app.library_manager.collection = app_state.library_collection;

        app
    }

    /// Initialize audio output with CPAL.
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

        let mut mono_buffer = vec![0.0f32; buffer_size as usize];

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

    /// Send a command to the audio thread (non-blocking).
    fn send_command(&self, cmd: AudioCommand) {
        if let Some(ref tx) = self.command_tx {
            let _ = tx.try_send(cmd);
        }
    }

    /// Load a WAV file as an instrument via native file dialog.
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

    /// Load a specific WAV file path as an instrument.
    pub fn load_instrument(&mut self, path: &str) -> Result<(), Box<dyn std::error::Error>> {
        self.send_command(AudioCommand::LoadWav {
            path: path.to_string(),
        });
        self.loaded_instrument = Some(path.to_string());
        Ok(())
    }

    /// Send a MIDI note on message to the audio thread.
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

    /// Send a MIDI note off message to the audio thread.
    pub fn midi_note_off(&mut self, note: u8, channel: u8) {
        self.send_command(AudioCommand::NoteOff { note, channel });
        self.midi_keyboard.note_off(note);
        self.midi_visualizer.process_message(&MidiMessage::NoteOff {
            note,
            velocity: 0,
            channel,
        });
    }

    /// Initialize MIDI input and list available ports.
    pub fn init_midi(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let midi_engine = self.midi_engine.as_mut().ok_or("Audio not initialized")?;
        midi_engine.scan_ports();
        self.available_midi_ports = midi_engine.ports().iter().map(|p| p.name.clone()).collect();
        Ok(())
    }

    /// Connect to a MIDI input port by index.
    pub fn connect_midi_port(
        &mut self,
        port_index: usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let midi_engine = self
            .midi_engine
            .as_mut()
            .ok_or("MIDI engine not initialized")?;
        midi_engine.connect(port_index)?;
        self.selected_midi_port = midi_engine.selected_port_name();
        Ok(())
    }

    /// Disconnect from the current MIDI port.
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

    /// Toggle sidebar visibility.
    pub fn toggle_sidebar(&mut self) {
        self.sidebar_open = !self.sidebar_open;
    }

    /// Is sidebar open?
    pub fn is_sidebar_open(&self) -> bool {
        self.sidebar_open
    }

    /// Poll the instrument loader for async load completion.
    fn poll_loader(&mut self) {
        self.loader.poll();
        match self.loader.state() {
            crate::ui::services::instrument_loader::LoaderServiceState::Loaded(id) => {
                if let Some(def) = self.loader.engine().get_instrument(*id) {
                    self.instrument_view.set_instrument((*def).clone());
                    self.loaded_instrument = Some(def.name.clone());
                    // Update keyboard from instrument zones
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
                    let ks_notes: Vec<nexus_core::NoteNumber> =
                        def.keyswitches.iter().map(|k| k.note).collect();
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

    /// Load an instrument asynchronously from a path.
    pub fn load_instrument_async(&mut self, path: std::path::PathBuf) {
        self.loader.load_instrument_async(path);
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
                    let added = self
                        .library_manager
                        .register_library(&dir, cover.clone(), instrument_paths);
                    if added > 0 {
                        let _ = self.save_library_state();
                        let name = dir
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("Biblioteca")
                            .to_string();

                        // ── Processar capa da biblioteca ──
                        // Se houve capa local encontrada na pasta, copiar para armazenamento permanente
                        if let Some(cover_path) = &cover {
                            let lib_id = format!(
                                "lib_{}",
                                self.hash_dir(&dir)
                            );
                            self.copy_cover_to_storage(&lib_id, &name, cover_path);
                        }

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
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Max), |ui| {
                    notifications.show(ui, theme_ref);
                });
            });

        // Request repaint for audio metering and keyboard visual updates
        ctx.request_repaint_after(std::time::Duration::from_millis(30));
    }
}

impl DesktopApp {
    /// Empty state: shown in the Play tab when no instrument is loaded.
    /// Center: large icon, 20 px title, one line of explanation.
    fn show_empty_state(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();

        ui.vertical_centered(|ui| {
            ui.add_space(60.0);

            // Large icon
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

    /// Play tab: shows playable instruments as cards with cover + name.
    /// When an instrument is loaded, shows the instrument screen with knobs.
    /// Click loads the instrument, opens its controls and activates the keyboard.
    fn show_play_tab(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();

        // If an instrument is loaded, show the instrument screen with controls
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

        // Collect playable instruments (clone data to avoid borrow conflicts)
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
                )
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

        // Responsive grid of instrument cards: compute columns from available width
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
                                // Cover area
                                let cover_size = 72.0;
                                let cover_rect = egui::Rect::from_center_size(
                                    egui::pos2(ui.cursor().min.x + cover_size / 2.0, ui.cursor().min.y + cover_size / 2.0),
                                    egui::Vec2::splat(cover_size),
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

                                // Name
                                ui.label(
                                    egui::RichText::new(name)
                                        .strong()
                                        .size(14.0)
                                        .color(theme.text_primary),
                                );

                                ui.add_space(4.0);

                                // Format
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

    /// Biblioteca tab: navegador visual de bibliotecas por cards de capa.
    /// Clicar em uma biblioteca seleciona-a e mostra seus instrumentos.
    fn show_biblioteca_tab(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();

        // ── Cabeçalho da aba ──
        ui.label(
            egui::RichText::new("Biblioteca")
                .strong()
                .size(20.0)
                .color(theme.text_primary),
        );
        ui.add_space(8.0);

        // Busca por nome de biblioteca
        ui.label(
            egui::RichText::new("Buscar biblioteca...")
                .strong()
                .size(13.0)
                .color(theme.text_secondary),
        );
        ui.add_space(4.0);
        self.search_filter.show(ui, &theme);
        ui.add_space(12.0);

        // ── Filtros avançados (recolhível, secundário) ──
        egui::CollapsingHeader::new("Filtros avançados")
            .default_open(false)
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("Formato de arquivo")
                        .strong()
                        .size(13.0)
                        .color(theme.text_secondary),
                );
                ui.add_space(4.0);

                let filters = [
                    ("WAV / AIFF / FLAC / OPUS", "audio"),
                    ("SFZ", "sfz"),
                    ("Kontakt (NKI/NKM/NCW/NICNT)", "kontakt"),
                    ("EastWest (EWI)", "eastwest"),
                    ("Decent Sampler (DSPRESET/DSLIBRARY)", "decent"),
                ];
                for (label, _key) in filters {
                    let state = self.filter_states.entry(label.to_string()).or_insert(false);
                    ui.horizontal(|ui| {
                        ui.add_space(4.0);
                        ui.checkbox(state, label);
                        ui.add_space(4.0);
                    });
                    ui.add_space(4.0);
                }
                ui.add_space(4.0);
            });

        ui.add_space(12.0);

        // ── Coleção de bibliotecas como cards ──
        let libraries: Vec<(String, String, Option<PathBuf>, usize, Vec<String>)> = self
            .library_manager
            .collection
            .libraries
            .iter()
            .filter(|lib| {
                // Busca por nome
                if !self.search_filter.query.is_empty()
                    && !lib.name.to_lowercase().contains(&self.search_filter.query.to_lowercase())
                {
                    return false;
                }
                true
            })
            .map(|lib| {
                // Contar instrumentos e coletar formatos
                let inst_count = lib.instrument_ids.len();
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
                ui.add_space(60.0);
                ui.painter().text(
                    ui.cursor().center(),
                    egui::Align2::CENTER_CENTER,
                    "📚",
                    egui::FontId::proportional(48.0),
                    theme.text_secondary,
                );
                ui.add_space(24.0);
                ui.label(
                    egui::RichText::new("Nenhuma biblioteca cadastrada")
                        .strong()
                        .size(20.0)
                        .color(theme.text_primary),
                );
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Clique em \u{2795} para adicionar uma pasta de instrumentos")
                        .color(theme.text_secondary),
                );
            });
        } else {
            let mut clicked_lib_id: Option<String> = None;
            // Grade responsiva de cards de biblioteca
            let available_width = ui.available_width();
            let card_w = 220.0;
            let card_h = 260.0;
            let spacing = 16.0;
            let min_cols = 2;
            let max_cols = 6;
            let cols = (available_width / (card_w + spacing)).floor() as usize;
            let cols = cols.clamp(min_cols, max_cols);

            let is_selected_map: std::collections::HashSet<String> =
                self.selected_library_id
                    .as_ref()
                    .map(|id| std::collections::HashSet::from([id.clone()]))
                    .unwrap_or_default();

            egui::Grid::new("library_card_grid")
                .num_columns(cols)
                .spacing([spacing, spacing])
                .show(ui, |ui| {
                    for (lib_id, lib_name, cover_path, inst_count, formats) in &libraries {
                        let is_selected = is_selected_map.contains(lib_id);

                        // Formato primário (primeiro formato encontrado)
                        let primary_format = formats.first().map(|f| f.as_str()).unwrap_or("");

                        egui::Frame::none()
                            .fill(if is_selected {
                                theme.bg_active
                            } else {
                                theme.bg_panel
                            })
                            .stroke(egui::Stroke::new(
                                1.5_f32,
                                if is_selected {
                                    theme.accent
                                } else {
                                    theme.border
                                },
                            ))
                            .rounding(12.0)
                            .inner_margin(egui::Margin::same(12.0))
                            .show(ui, |ui| {
                                ui.set_min_size(egui::Vec2::new(card_w, card_h));
                                ui.vertical_centered(|ui| {
                                    // ── Área da capa ──
                                    let cover_size = 140.0;
                                    let cover_rect = egui::Rect::from_center_size(
                                        egui::pos2(
                                            ui.cursor().min.x + cover_size / 2.0,
                                            ui.cursor().min.y + cover_size / 2.0,
                                        ),
                                        egui::Vec2::splat(cover_size),
                                    );

                                    // Desenha placeholder de capa
                                    ui.painter().rect_filled(cover_rect, 10.0, theme.bg_surface);
                                    ui.painter().rect_stroke(
                                        cover_rect,
                                        10.0,
                                        egui::Stroke::new(1.0_f32, theme.border),
                                    );

                                    // Tenta carregar e desenhar imagem de capa
                                    if let Some(path) = cover_path {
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
                                            // Placeholder com ícone de pasta
                                            ui.painter().text(
                                                cover_rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                "📁",
                                                egui::FontId::proportional(32.0),
                                                theme.text_secondary,
                                            );
                                        }
                                    } else {
                                        // Sem capa - placeholder com nota musical
                                        ui.painter().text(
                                            cover_rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            "♪",
                                            egui::FontId::proportional(32.0),
                                            theme.text_secondary,
                                        );
                                    }

                                    ui.add_space(12.0);

                                    // ── Nome da biblioteca ──
                                    ui.label(
                                        egui::RichText::new(lib_name)
                                            .strong()
                                            .size(15.0)
                                            .color(theme.text_primary),
                                    );

                                    ui.add_space(4.0);

                                    // ── Criador ──
                                    let creator_name = self
                                        .library_manager
                                        .collection
                                        .libraries
                                        .iter()
                                        .find(|l| l.id == *lib_id)
                                        .and_then(|l| {
                                            self.library_manager
                                                .collection
                                                .creators
                                                .iter()
                                                .find(|c| c.id == l.creator_id)
                                                .map(|c| c.name.clone())
                                        })
                                        .unwrap_or_else(|| "Desconhecido".to_string());
                                    ui.label(
                                        egui::RichText::new(creator_name)
                                            .size(12.0)
                                            .color(theme.text_secondary),
                                    );

                                    ui.add_space(4.0);

                                    // ── Indicador de formato e contagem ──
                                    if !primary_format.is_empty() {
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{} itens • {}",
                                                inst_count, primary_format
                                            ))
                                            .size(11.0)
                                            .color(theme.text_disabled),
                                        );
                                    } else {
                                        ui.label(
                                            egui::RichText::new(format!("{} itens", inst_count))
                                                .size(11.0)
                                                .color(theme.text_disabled),
                                        );
                                    }
                                });
                            });

                        let card_rect = ui.available_rect_before_wrap();
                        let response = ui.interact(
                            card_rect,
                            ui.id().with(lib_id),
                            egui::Sense::click(),
                        );
                        if response.clicked() {
                            clicked_lib_id = Some(lib_id.clone());
                        }
                        if response.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        ui.end_row();
                    }
                });

            if let Some(lib_id) = clicked_lib_id {
                self.selected_library_id = Some(lib_id);
                self.selected_instrument_id = None;
            }
        }

        // ── Instrumentos da biblioteca selecionada ──
        let Some(lib_id) = self.selected_library_id.clone() else {
            return;
        };
        ui.add_space(16.0);
        ui.separator();
        ui.add_space(8.0);

        ui.horizontal(|ui| {
            if ui.button("◀ Voltar às bibliotecas").clicked() {
                self.selected_library_id = None;
                self.selected_instrument_id = None;
            }
            ui.add_space(8.0);
            // Nome da biblioteca selecionada
            let lib_name = self
                .library_manager
                .collection
                .libraries
                .iter()
                .find(|l| l.id == lib_id)
                .map(|l| l.name.clone())
                .unwrap_or_default();
            ui.label(
                egui::RichText::new(lib_name)
                    .strong()
                    .size(16.0)
                    .color(theme.text_primary),
            );
        });
        ui.add_space(12.0);

        // Lista de instrumentos da biblioteca
        let lib_instruments: Vec<crate::ui::library::models::BrowserInstrument> = self
            .library_manager
            .collection
            .instruments
            .iter()
            .filter(|i| i.library_id == lib_id)
            .cloned()
            .collect();

            if lib_instruments.is_empty() {
                ui.label(
                    egui::RichText::new("Nenhum instrumento nesta biblioteca")
                        .color(theme.text_secondary),
                );
            } else {
                // Grid de instrumentos da biblioteca
                let avail_w = ui.available_width();
                let inst_card_w = 140.0;
                let inst_card_h = 180.0;
                let inst_spacing = 12.0;
                let inst_cols = (avail_w / (inst_card_w + inst_spacing)).floor() as usize;
                let inst_cols = inst_cols.clamp(2, 8);

                let mut clicked_inst_id: Option<String> = None;
                let selected_inst_id = self.selected_instrument_id.clone();

                egui::Grid::new("library_instrument_grid")
                    .num_columns(inst_cols)
                    .spacing([inst_spacing, inst_spacing])
                    .show(ui, |ui| {
                        for inst in &lib_instruments {
                            let is_inst_selected =
                                selected_inst_id.as_ref() == Some(&inst.id);

                            egui::Frame::none()
                                .fill(if is_inst_selected {
                                    theme.bg_active
                                } else {
                                    theme.bg_panel
                                })
                                .stroke(egui::Stroke::new(
                                    1.0_f32,
                                    if is_inst_selected {
                                        theme.accent
                                    } else {
                                        theme.border
                                    },
                                ))
                                .rounding(10.0)
                                .inner_margin(egui::Margin::same(10.0))
                                .show(ui, |ui| {
                                    ui.set_min_size(egui::Vec2::new(inst_card_w, inst_card_h));
                                    ui.vertical_centered(|ui| {
                                        // Capa do instrumento
                                        let cover_size = 64.0;
                                        let cover_rect = egui::Rect::from_center_size(
                                            egui::pos2(
                                                ui.cursor().min.x + cover_size / 2.0,
                                                ui.cursor().min.y + cover_size / 2.0,
                                            ),
                                            egui::Vec2::splat(cover_size),
                                        );
                                        ui.painter().rect_filled(cover_rect, 8.0, theme.bg_surface);
                                        ui.painter().rect_stroke(
                                            cover_rect,
                                            8.0,
                                            egui::Stroke::new(1.0_f32, theme.border),
                                        );
                                        let icon = match inst.format.as_str() {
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
                                            egui::RichText::new(&inst.name)
                                                .strong()
                                                .size(13.0)
                                                .color(theme.text_primary),
                                        );

                                        ui.add_space(4.0);

                                        ui.label(
                                            egui::RichText::new(&inst.format)
                                                .size(11.0)
                                                .color(theme.text_disabled),
                                        );
                                    });
                                });

                            let inst_rect = ui.available_rect_before_wrap();
                            let inst_response = ui.interact(
                                inst_rect,
                                ui.id().with(&inst.id),
                                egui::Sense::click(),
                            );
                            if inst_response.clicked() {
                                clicked_inst_id = Some(inst.id.clone());
                            }
                            ui.end_row();
                        }
                    });

                if let Some(inst_id) = clicked_inst_id {
                    self.load_instrument_by_id(&inst_id);
                    self.selected_instrument_id = Some(inst_id);
                }
            }

        // ── Botão "+" adicionar biblioteca (sempre visível no fundo) ──
        ui.add_space(16.0);
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
            let btn_size = 56.0;
            let (rect, response) = ui.allocate_exact_size(
                [btn_size, btn_size].into(),
                egui::Sense::click(),
            );
            let center = rect.center();
            let hovered = response.hovered();
            let painter = ui.painter();

            painter.circle_filled(
                center,
                btn_size / 2.0,
                if hovered { theme.accent_hover } else { theme.accent },
            );
            painter.circle_stroke(
                center,
                btn_size / 2.0,
                egui::Stroke::new(1.5_f32, theme.border),
            );

            let half = btn_size / 4.0;
            let line_stroke = egui::Stroke::new(3.0_f32, egui::Color32::WHITE);
            painter.line_segment(
                [
                    egui::pos2(center.x - half, center.y),
                    egui::pos2(center.x + half, center.y),
                ],
                line_stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(center.x, center.y - half),
                    egui::pos2(center.x, center.y + half),
                ],
                line_stroke,
            );

            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Adicionar biblioteca")
                    .color(theme.text_primary)
                    .strong(),
            );

            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if response.clicked() {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.start_library_scan(dir);
                }
            }

            if let Some(err) = &self.scan_error {
                ui.add_space(8.0);
                ui.colored_label(theme.error, err);
            }
        });
    }

    /// Instrument screen: cover + full-width name at the top, then
    /// side-by-side blocks (only blocks with parameters), with knobs.
    fn show_instrument_screen(&mut self, ui: &mut egui::Ui) {
        let def = match &self.instrument_view.definition {
            Some(def) => def,
            None => return,
        };
        let theme = self.theme.clone();

        // Capa + nome, largura total
        egui::Frame::none()
            .fill(theme.bg_panel)
            .stroke(egui::Stroke::new(1.0_f32, theme.border))
            .rounding(10.0)
            .inner_margin(egui::Margin::same(16.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Cover placeholder / art
                    let cover_rect = egui::Rect::from_center_size(
                        ui.cursor().min + egui::Vec2::new(32.0, 32.0),
                        egui::Vec2::splat(64.0),
                    );
                    ui.painter().rect_filled(cover_rect, 8.0, theme.bg_surface);
                    ui.painter().rect_stroke(
                        cover_rect,
                        8.0,
                        egui::Stroke::new(1.0_f32, theme.border),
                    );
                    ui.painter().text(
                        cover_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "♪",
                        egui::FontId::proportional(32.0),
                        theme.text_secondary,
                    );

                    ui.add_space(16.0);

                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(&def.name)
                                .strong()
                                .size(20.0)
                                .color(theme.text_primary),
                        );
                        if let Some(vendor) = &def.vendor {
                            ui.label(
                                egui::RichText::new(vendor)
                                    .color(theme.text_secondary)
                                    .small(),
                            );
                        }
                    });
                });
            });

        ui.add_space(8.0);

        // Blocos lado a lado — só os que têm parâmetros, com knobs
        let instrument_id = self
            .loader
            .engine()
            .list_instruments()
            .first()
            .copied();
        if let Some(id) = instrument_id {
            self.parameter_panel
                .show(ui, &theme, self.loader.engine_mut(), id);
        }
    }

    /// Start scanning a folder picked by the user.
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

    /// Build cover paths keyed by instrument id from the current collection.
    fn build_library_covers(&self) -> std::collections::HashMap<String, Option<PathBuf>> {
        let mut covers = std::collections::HashMap::new();
        for lib in &self.library_manager.collection.libraries {
            let cover = lib.cover_path.clone();
            for inst_id in &lib.instrument_ids {
                covers.insert(inst_id.clone(), cover.clone());
            }
        }
        covers
    }

    /// Load the instrument with the given id from the library collection.
    fn load_instrument_by_id(&mut self, id: &str) {
        let inst = match self
            .library_manager
            .collection
            .instruments
            .iter()
            .find(|i| i.id == id)
            .cloned()
        {
            Some(inst) => inst,
            None => return,
        };
        let path = inst.file_path.clone();
        self.favorites_recents.add_recent(id.to_string());
        let _ = self.save_library_state();
        self.load_instrument_async(path);
        self.notifications
            .info(format!("Carregando: {}", inst.name));
    }

    /// Persist library folders + collection to disk.
    fn save_library_state(&self) -> std::io::Result<()> {
        let state = crate::ui::services::persistence::AppState {
            schema_version: crate::ui::services::persistence::SCHEMA_VERSION,
            library_collection: self.library_manager.collection.clone(),
            favorite_instrument_ids: self.favorites_recents.favorites.clone(),
            recent_instrument_ids: self.favorites_recents.recents.clone(),
            library_dirs: self.library_manager.library_dirs.clone(),
            window_size: None,
            theme_variant: self.theme.variant.label().to_string(),
        };
        self.persistence.save(&state)
    }

    /// Calcula o mesmo hash usado por LibraryManager::register_library para gerar o lib_id.
    fn hash_dir(&self, dir: &std::path::Path) -> u64 {
        let dir_str = dir.to_string_lossy().to_string();
        dir_str
            .bytes()
            .fold(0u64, |acc, b| acc.wrapping_add(b as u64) * 31)
    }

    /// Copia uma capa encontrada na pasta da biblioteca para o armazenamento permanente do NEXUS
    /// e registra no manifesto de capas.
    fn copy_cover_to_storage(
        &mut self,
        lib_id: &str,
        lib_name: &str,
        cover_path: &std::path::Path,
    ) {
        // Se já temos uma capa válida para esta biblioteca, não sobrescreve
        if self.cover_downloader.has_cover(lib_id) {
            return;
        }

        // Determina o formato com base na extensão do arquivo
        let format = cover_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_uppercase());

        // Caminho de destino: <covers_dir>/<format>/<lib_id>.<ext>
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

        // Copia o arquivo
        match std::fs::copy(cover_path, &dest_path) {
            Ok(_) => {
                // Registra no manifesto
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

                // Atualiza a library_manager com o novo caminho da capa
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

    /// Settings window content: category column on the left, content on the right.
    /// Uses allocate_ui to properly constrain column widths without overlap.
    fn show_settings_window(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();

        ui.horizontal(|ui| {
            // ── Left column: categories (fixed 150px) ──
            ui.allocate_ui(egui::Vec2::new(150.0, ui.available_height()), |left_ui| {
                left_ui.add_space(8.0);

                for tab in [
                    SettingsTab::Appearance,
                    SettingsTab::Libraries,
                    SettingsTab::Audio,
                    SettingsTab::Midi,
                ] {
                    let is_active = self.settings_tab == tab;

                    // Draw active background highlight
                    if is_active {
                        let btn_rect = left_ui.available_rect_before_wrap();
                        left_ui.painter().rect_filled(btn_rect.shrink(4.0), 6.0, theme.accent);
                    }

                    let response = left_ui.add(
                        egui::Label::new(
                            egui::RichText::new(tab.label())
                                .strong()
                                .color(if is_active {
                                    egui::Color32::WHITE
                                } else {
                                    theme.text_secondary
                                }),
                        )
                        .sense(egui::Sense::click()),
                    );
                    if response.clicked() {
                        self.settings_tab = tab;
                    }

                    left_ui.add_space(6.0);
                }

                left_ui.add_space(8.0);
            });

            ui.add_space(12.0);

            // ── Right column: content (fills remaining width) ──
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
                // Encontrar a biblioteca correspondente
                let lib = self
                    .library_manager
                    .collection
                    .libraries
                    .iter()
                    .find(|l| {
                        self.hash_dir(dir) == format!("lib_{}", self.hash_dir(dir)).parse::<u64>().unwrap_or(0)
                            && l.name == dir.file_name().unwrap_or_default().to_string_lossy()
                    });

                let lib_id = lib.map(|l| l.id.clone());
                let has_cover = lib_id
                    .as_ref()
                    .map(|id| self.cover_downloader.has_cover(id))
                    .unwrap_or(false);

                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(dir.to_string_lossy().to_string())
                            .color(theme.text_primary)
                            .small(),
                    );

                    // Status da capa
                    if has_cover {
                        ui.colored_label(theme.success, "✓ Capa");
                    } else {
                        ui.colored_label(theme.text_disabled, "Sem capa");
                    }

                    if ui.button("Remover").clicked() {
                        self.library_manager.remove_library_dir(dir);
                        // Rebuild collection without this dir's instruments
                        let _ = self.save_library_state();
                    }
                });

                // Controles de capa para esta biblioteca
                if let Some(lib_id) = &lib_id {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_space(20.0);
                        ui.label("Capa da biblioteca:").small();

                        // Botão para selecionar imagem local
                        if ui.button("Selecionar imagem…").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Imagem", &["jpg", "jpeg", "png", "webp"])
                                .pick_file()
                            {
                                self.copy_cover_to_storage(lib_id, &dir.to_string_lossy(), &path);
                            }
                        };

                        // Campo de URL para download
                        ui.add_space(8.0);
                        let url_input = ui.add(
                            egui::TextEdit::singleline(&mut String::new())
                                .hint_text("URL da capa")
                                .desired_width(200.0),
                        );

                        if ui.button("Baixar").clicked() {
                            // Nota: precisaríamos armazenar a URL digitada.
                            // Por simplicidade, esta é uma interface básica.
                            let _ = url_input;
                        }

                        if ui.button("Remover capa").clicked() {
                            let _ = self.cover_downloader.remove_cover(lib_id);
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
                self.library_manager.add_library_dir(dir);
                let _ = self.save_library_state();
            }
        }

        if ui.button("Reindexar tudo").clicked() {
            self.notifications
                .info("Reindexando todas as pastas…".to_string());
            // Re-run scan for all dirs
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

    /// Left sidebar: search + filters, collapsible. Filters apply to the active tab.
    fn show_search_filters_sidebar(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();

        ui.vertical(|ui| {
            ui.set_min_width(260.0);
            ui.set_max_width(260.0);
            ui.add_space(16.0);

            // Search bar (label rendered inside search_filter.show)
            self.search_filter.show(ui, &theme);

            ui.add_space(16.0);

            // Collapsible filters
            egui::CollapsingHeader::new("Filtros")
                .default_open(false)
                .show(ui, |ui| {
                    ui.add_space(4.0);

                    let filters = [
                        "WAV / AIFF / FLAC / OPUS",
                        "SFZ",
                        "Kontakt (NKI/NKM/NCW/NICNT)",
                        "EastWest (EWI)",
                        "Decent Sampler (DSPRESET/DSLIBRARY)",
                    ];
                    for label in filters {
                        let state = self.filter_states.entry(label.to_string()).or_insert(false);
                        ui.horizontal(|ui| {
                            ui.add_space(4.0);
                            ui.checkbox(state, label);
                            ui.add_space(4.0);
                        });
                        ui.add_space(4.0);
                    }

                    ui.add_space(4.0);
                });

            ui.add_space(16.0);
        });
    }

    /// Sidebar: Instrumento, Busca, Biblioteca grid (3 columns).
    fn show_sidebar(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(280.0);
        ui.set_max_width(280.0);

        ui.vertical(|ui| {
            // Instrumento carregado section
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

            // Busca
            ui.label(
                egui::RichText::new("Busca")
                    .strong()
                    .color(self.theme.text_primary),
            );
            ui.text_edit_singleline(&mut self.search_filter.query);
            ui.add_space(8.0);

            // Biblioteca grid
            ui.label(
                egui::RichText::new("Biblioteca")
                    .strong()
                    .color(self.theme.text_primary),
            );

            // Build instrument list for grid
            let instruments: Vec<crate::ui::library::models::BrowserInstrument> = self
                .library_manager
                .collection
                .instruments
                .iter()
                .cloned()
                .collect();
            self.library_grid.set_instruments(instruments);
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

            // Favoritos / Recentes (collapsed summary)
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

    /// Header strip: instrument name + config button.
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
                    // Config
                }
                ui.add_space(4.0);
                if ui.button("☰").clicked() {
                    self.sidebar_open = !self.sidebar_open;
                }
            });
        });
    }

    /// Main content: performance area + sound panel.
    fn show_main_content(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            // Performance area (instrument info + articulations)
            ui.set_min_height(0.0);
            ui.set_max_height(f32::INFINITY);
            self.show_performance_area(ui);
            ui.separator();
            ui.add_space(8.0);

            // Sound panel
            self.sound_panel.show(ui, &self.theme);
        });
    }

    /// Performance area: instrument info + articulations.
    fn show_performance_area(&mut self, ui: &mut egui::Ui) {
        ui.set_min_height(200.0);
        ui.set_max_height(f32::INFINITY);

        egui::Frame::none()
            .fill(self.theme.bg_panel)
            .stroke(egui::Stroke::new(1.0, self.theme.border))
            .inner_margin(12.0)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    // Instrument name
                    if let Some(ref def) = self.instrument_view.definition {
                        ui.label(
                            egui::RichText::new(&def.name)
                                .strong()
                                .size(20.0)
                                .color(self.theme.text_primary),
                        );
                        ui.add_space(4.0);

                        // Articulation view
                        if let Some(id) = self.loader.engine().list_instruments().first().copied()
                        {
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

    /// Keyboard bar at bottom.
    fn show_keyboard_bar(&mut self, ui: &mut egui::Ui) {
        ui.set_min_height(96.0);
        ui.set_max_height(96.0);

        // MIDI keyboard spans full width
        let first_id = self.loader.engine().list_instruments().first().copied();
        if let Some(id) = first_id {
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
        } else {
            ui.vertical_centered(|ui| {
                ui.add_space(20.0);
                ui.label(
                    egui::RichText::new("Carregue um instrumento para tocar")
                        .color(self.theme.text_secondary),
                );
            });
        }
    }
}

    #[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_app_creates() {
        let app = DesktopApp::new();
        assert!(!app.is_audio_running);
        assert!(app.command_tx.is_none());
        assert!(app.is_sidebar_open());
        assert!(matches!(app.navigation.active_tab, AppTab::Play));
    }
}
