//! Desktop application for NEXUS Sampler.
//!
//! egui-based UI with CPAL audio backend, native file dialog (rfd),
//! and real MIDI input (midir). All audio thread communication uses
//! lock-free channels to avoid blocking the real-time thread.
//!
//! Phase 2.4.7: Professional UI with PLAY and BIBLIOTECA tabs,
//! colored MIDI keyboard, hierarchical instrument browser, and
//! async instrument loading integrated with nexus-instrument-engine.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::Sender;
use egui::Context;
use nexus_audio_engine::AudioEngine;
use nexus_core::MidiMessage;
use nexus_midi_engine::MidiEngine;
use nexus_sample_engine::{AudioCommand, MemoryBudget, SampleEngine};
use nexus_settings::Settings;
use rfd::FileDialog;

pub mod ui;

use crate::ui::navigation::{AppTab, Navigation};
use crate::ui::play::{
    articulation_view::ArticulationView, instrument_view::InstrumentView,
    key_switch_visualizer::KeySwitchVisualizer, midi_keyboard::MidiKeyboard,
    midi_visualizer::MidiVisualizer, parameter_panel::ParameterPanel,
};
use crate::ui::services::{
    instrument_loader::InstrumentLoaderService, library_manager::LibraryManager,
    notifications::NotificationManager, persistence::PersistenceManager,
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

    // Phase 2.4.7: UI state
    theme: Theme,
    navigation: Navigation,
    loader: InstrumentLoaderService,
    library_manager: LibraryManager,
    library_browser: crate::ui::library::library_browser::LibraryBrowser,
    persistence: PersistenceManager,

    // PLAY tab components
    instrument_view: InstrumentView,
    parameter_panel: ParameterPanel,
    articulation_view: ArticulationView,
    midi_keyboard: MidiKeyboard,
    midi_visualizer: MidiVisualizer,
    key_switch_visualizer: KeySwitchVisualizer,

    // Library tab state
    search_filter: crate::ui::library::search_filter::SearchFilter,
    favorites_recents: crate::ui::library::favorites::FavoritesRecents,
    manage_dialog: crate::ui::library::manage_dialog::ManageDialog,
}

impl DesktopApp {
    pub fn new() -> Self {
        let config_dir = std::env::temp_dir().join("nexus-sampler");
        let persistence = PersistenceManager::new(config_dir.clone());

        // Load saved state if available
        let _app_state = persistence.load().unwrap_or_default();

        Self {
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

            instrument_view: InstrumentView::new(),
            parameter_panel: ParameterPanel::new(),
            articulation_view: ArticulationView::new(),
            midi_keyboard: MidiKeyboard::new(),
            midi_visualizer: MidiVisualizer::new(),
            key_switch_visualizer: KeySwitchVisualizer::new(),

            search_filter: crate::ui::library::search_filter::SearchFilter::new(),
            favorites_recents: crate::ui::library::favorites::FavoritesRecents::new(),
            manage_dialog: crate::ui::library::manage_dialog::ManageDialog::new(),
        }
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

    /// Render the PLAY tab.
    fn show_play_tab(&mut self, ui: &mut egui::Ui) {
        let first_id = self.loader.engine().list_instruments().first().copied();

        ui.horizontal(|ui| {
            // Left column: instrument view + keyboard
            ui.vertical(|ui| {
                self.instrument_view.show(ui, &self.theme);
                ui.separator();

                if let Some(id) = first_id {
                    self.articulation_view
                        .show(ui, &self.theme, &self.loader.engine(), id);
                } else {
                    // Drag-and-drop zone when no instrument loaded
                    self.show_drop_zone(ui);
                }
                ui.separator();

                if let Some(id) = first_id {
                    self.midi_keyboard
                        .show(ui, &self.theme, &self.loader.engine(), id);
                } else {
                    ui.add_space(200.0);
                }
            });

            ui.separator();

            // Right column: parameters + MIDI visualizer
            ui.vertical(|ui| {
                if let Some(id) = first_id {
                    self.parameter_panel
                        .show(ui, &self.theme, &self.loader.engine(), id);
                } else {
                    ui.label(
                        egui::RichText::new("No instrument loaded")
                            .color(self.theme.text_secondary),
                    );
                }
                ui.separator();

                self.midi_visualizer.show(ui, &self.theme);
                ui.separator();
                self.key_switch_visualizer.show(ui, &self.theme);
            });
        });

        // Loader status
        match self.loader.state() {
            crate::ui::services::instrument_loader::LoaderServiceState::Loading(_) => {
                ui.label(
                    egui::RichText::new("Carregando instrumento...")
                        .color(self.theme.text_secondary),
                );
                if let Some(p) = self.loader.progress() {
                    ui.add(egui::ProgressBar::new(p));
                }
            }
            crate::ui::services::instrument_loader::LoaderServiceState::Failed(_, msg) => {
                ui.colored_label(self.theme.error, format!("Erro ao carregar: {}", msg));
                if ui.button("Limpar erro").clicked() {
                    self.loader.clear_error();
                }
            }
            _ => {}
        }
    }

    /// Render the BIBLIOTECA tab.
    fn show_biblioteca_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            // Left: browser
            ui.vertical(|ui| {
                self.search_filter.show(ui, &self.theme);
                ui.separator();
                self.library_browser.show(ui, &self.theme);
            });

            ui.separator();

            // Right: instrument list + favorites/recents
            ui.vertical(|ui| {
                self.instrument_list_panel(ui);
                ui.separator();
                self.favorites_recents.show(ui, &self.theme);
            });
        });
    }

    /// Instrument list panel within the BIBLIOTECA tab.
    fn instrument_list_panel(&mut self, ui: &mut egui::Ui) {
        let instruments: Vec<crate::ui::library::models::BrowserInstrument> = self
            .library_manager
            .collection
            .instruments
            .iter()
            .cloned()
            .collect();
        let mut list = crate::ui::library::instrument_list::InstrumentList::new();
        list.set_instruments(instruments);
        if let Some(id) = list.show(ui, &self.theme) {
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
    }

    /// Drag-and-drop zone shown when no instrument is loaded.
    fn show_drop_zone(&self, ui: &mut egui::Ui) {
        egui::Frame::none()
            .fill(self.theme.bg_panel)
            .stroke(self.theme.border_stroke())
            .inner_margin(32.0)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(20.0);
                    ui.label(
                        egui::RichText::new("Arraste um arquivo de instrumento aqui")
                            .color(self.theme.text_secondary),
                    );
                    ui.label(
                        egui::RichText::new("WAV, AIFF, FLAC, SFZ, DS Preset, NKI, EWI, OPUS")
                            .small()
                            .color(self.theme.text_disabled),
                    );
                    ui.add_space(20.0);
                });
            });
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

        // Top menu bar with tabs
        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading(egui::RichText::new("NEXUS Sampler").strong());
                ui.separator();

                let tab_changed = self.navigation.show_tab_bar(ui, &self.theme);
                let _ = tab_changed;

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Theme toggle
                    let theme_label = match self.theme.variant {
                        crate::ui::theme::ThemeVariant::Dark => "☀️ Claro",
                        crate::ui::theme::ThemeVariant::Light => "🌙 Escuro",
                    };
                    if ui.button(theme_label).clicked() {
                        self.theme = match self.theme.variant {
                            crate::ui::theme::ThemeVariant::Dark => Theme::light(),
                            crate::ui::theme::ThemeVariant::Light => Theme::dark(),
                        };
                    }
                    ui.separator();

                    if self.manage_dialog.open {
                        if ui.button("Fechar Gerenciador").clicked() {
                            self.manage_dialog.open = false;
                        }
                    } else {
                        if ui.button("Gerenciar Bibliotecas").clicked() {
                            self.manage_dialog.open = true;
                        }
                    }
                });
            });
        });

        // Main content area split into two tabs
        egui::CentralPanel::default().show(ctx, |ui| match self.navigation.active_tab {
            AppTab::Play => self.show_play_tab(ui),
            AppTab::Biblioteca => self.show_biblioteca_tab(ui),
        });

        // Manage dialog
        if self.manage_dialog.open {
            self.manage_dialog.show(ctx, &self.theme);
        }

        // Notifications (bottom-right corner)
        let screen_rect = ctx.available_rect();
        let notify_pos = egui::pos2(screen_rect.right() - 300.0, screen_rect.bottom() - 200.0);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_app_creates() {
        let app = DesktopApp::new();
        assert!(!app.is_audio_running);
        assert!(app.command_tx.is_none());
        assert!(matches!(app.navigation.active_tab, AppTab::Play));
    }
}
