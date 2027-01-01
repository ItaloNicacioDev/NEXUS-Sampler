//! VST3 Editor GUI for NEXUS Sampler.
//!
//! Provides an immediate-mode UI for the VST3 plugin, rendered inside the
//! DAW's window. Uses egui for rendering, synchronized with the instrument
//! engine's atomic parameters for host automation compatibility.
//!
//! The editor displays 7 parameters (Volume, Pan, Tune, Attack, Decay,
//! Sustain, Release) and an articulation selector, all connected to the
//! shared PluginInstance state.

use crate::vst3_ffi::{
    kResultOk, FUnknownVtbl, IEditController, IEditControllerVtbl, IPlugView, IPlugViewVtbl,
    IPluginBase, IPluginBaseVtbl, Tresult, Tribool,
};
use crate::webview2_host::WebView2HostState;
use crate::PluginInstance;
use log::info;
use std::sync::atomic::Ordering;
use std::sync::Arc;

// Simple theme colors for the VST3 editor (dark theme by default)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeVariant {
    Dark,
    Light,
}

impl Default for ThemeVariant {
    fn default() -> Self {
        Self::Dark
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub variant: ThemeVariant,
    pub bg_main: egui::Color32,
    pub bg_panel: egui::Color32,
    pub text_primary: egui::Color32,
    pub text_secondary: egui::Color32,
    pub accent: egui::Color32,
    pub accent_hover: egui::Color32,
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}

impl Theme {
    pub fn dark() -> Self {
        Self {
            variant: ThemeVariant::Dark,
            bg_main: egui::Color32::from_rgb(18, 18, 20),
            bg_panel: egui::Color32::from_rgb(26, 26, 30),
            text_primary: egui::Color32::from_rgb(230, 230, 235),
            text_secondary: egui::Color32::from_rgb(150, 150, 160),
            accent: egui::Color32::from_rgb(120, 160, 210),
            accent_hover: egui::Color32::from_rgb(150, 185, 230),
        }
    }

    pub fn light() -> Self {
        Self {
            variant: ThemeVariant::Light,
            bg_main: egui::Color32::from_rgb(240, 240, 242),
            bg_panel: egui::Color32::from_rgb(225, 225, 228),
            text_primary: egui::Color32::from_rgb(40, 40, 45),
            text_secondary: egui::Color32::from_rgb(100, 100, 105),
            accent: egui::Color32::from_rgb(60, 100, 160),
            accent_hover: egui::Color32::from_rgb(40, 80, 130),
        }
    }
}

// ============================================================================
// VST3 Editor (IPlugView) Implementation
// ============================================================================

/// The VST3 editor — renders inside the DAW's window.
///
/// Holds references to the instrument engine's atomic parameters so that
/// UI changes are immediately visible to the audio thread (lock-free via
/// AtomicF32), and host automation updates are reflected in the UI.
pub struct Vst3Editor {
    instance: Arc<PluginInstance>,
    ref_count: std::sync::atomic::AtomicU32,
    /// Current editor width (set by host via onSize)
    width: f64,
    /// Current editor height (set by host via onSize)
    height: f64,
    /// Theme for consistent visual styling
    theme: Theme,
    /// Host WebView2 opcional que hospeda o frontend Svelte compartilhado.
    /// Preservado separado do editor egui existente (que permanece como fallback).
    webview2: Option<WebView2HostState>,
}

impl Vst3Editor {
    pub fn new(instance: Arc<PluginInstance>) -> Self {
        Self {
            instance,
            ref_count: std::sync::atomic::AtomicU32::new(1),
            width: 400.0,
            height: 300.0,
            theme: Theme::dark(),
            webview2: None,
        }
    }

    pub fn as_iplugview_ptr(&self) -> *mut std::ffi::c_void {
        self as *const Vst3Editor as *mut std::ffi::c_void
    }

    /// Get the current theme
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Set the theme (dark/light)
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// Get the editor width
    pub fn width(&self) -> f64 {
        self.width
    }

    /// Get the editor height
    pub fn height(&self) -> f64 {
        self.height
    }
}

// FUnknown methods for editor
unsafe extern "C" fn editor_queryInterface(
    _this: *mut std::ffi::c_void,
    _iid: *const crate::vst3_ffi::FUID,
    _out: *mut *mut std::ffi::c_void,
) -> Tresult {
    // Editor only implements IPlugView, no other interfaces
    crate::vst3_ffi::kNoInterface
}

unsafe extern "C" fn editor_addRef(this: *mut std::ffi::c_void) -> u32 {
    let editor = unsafe { &mut *(this as *mut Vst3Editor) };
    editor
        .ref_count
        .fetch_add(1, Ordering::Relaxed)
        .wrapping_add(1)
}

unsafe extern "C" fn editor_release(this: *mut std::ffi::c_void) -> u32 {
    let editor = unsafe { &mut *(this as *mut Vst3Editor) };
    let count = editor
        .ref_count
        .fetch_sub(1, Ordering::Relaxed)
        .wrapping_sub(1);
    if count == 0 {
        unsafe {
            let _ = Box::from_raw(this as *mut Vst3Editor);
        }
    }
    count
}

pub(crate) static EDITOR_FUNKNOWN_VTABLE: FUnknownVtbl = FUnknownVtbl {
    queryInterface: editor_queryInterface,
    addRef: editor_addRef,
    release: editor_release,
};

// IPlugView methods (VST3's view interface)
// The IPlugView vtable inherits from IPluginBase, then adds view-specific methods.
// Since we don't have the full VST3 SDK, we define the key methods here.

/// IPlugView: get the plugin name
unsafe extern "C" fn editor_getName(
    _this: *mut std::ffi::c_void,
    name: *mut u16,
    max_size: u32,
) -> Tresult {
    let name_str = crate::PLUGIN_NAME;
    let bytes: Vec<u16> = name_str.encode_utf16().collect();
    let len = bytes.len().min(max_size as usize);
    if len > 0 {
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), name, len);
        }
    }
    Tresult::from(crate::vst3_ffi::kResultOk)
}

/// IPlugView: get the vendor name
unsafe extern "C" fn editor_getVendor(
    _this: *mut std::ffi::c_void,
    name: *mut u16,
    max_size: u32,
) -> Tresult {
    let vendor = crate::PLUGIN_VENDOR;
    let bytes: Vec<u16> = vendor.encode_utf16().collect();
    let len = bytes.len().min(max_size as usize);
    if len > 0 {
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), name, len);
        }
    }
    Tresult::from(crate::vst3_ffi::kResultOk)
}

/// IPlugView: get the version string
unsafe extern "C" fn editor_getVersion(
    _this: *mut std::ffi::c_void,
    version: *mut u16,
    max_size: u32,
) -> Tresult {
    let ver = crate::PLUGIN_VERSION;
    let bytes: Vec<u16> = ver.encode_utf16().collect();
    let len = bytes.len().min(max_size as usize);
    if len > 0 {
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), version, len);
        }
    }
    Tresult::from(crate::vst3_ffi::kResultOk)
}

pub(crate) static EDITOR_PLUGINBASE_VTABLE: crate::vst3_ffi::IPluginBaseVtbl =
    crate::vst3_ffi::IPluginBaseVtbl {
        unknown: &EDITOR_FUNKNOWN_VTABLE,
        getName: editor_getName,
        getVendor: editor_getVendor,
        getVersion: editor_getVersion,
    };

/// IPlugView: set size (host calls when window is resized)
unsafe extern "C" fn editor_setSize(
    _this: *mut std::ffi::c_void,
    width: f64,
    height: f64,
) -> Tresult {
    let editor = unsafe { &mut *(_this as *mut Vst3Editor) };
    editor.width = width;
    editor.height = height;
    // Redimensiona o WebView2 (se ativo) para preencher o editor.
    if let Some(ref webview2) = editor.webview2 {
        if let Err(e) = webview2.resize(width as u32, height as u32) {
            eprintln!("Falha ao redimensionar WebView2 no VST3: {e}");
        }
    }
    Tresult::from(crate::vst3_ffi::kResultOk)
}

/// IPlugView: get size (host queries preferred size)
unsafe extern "C" fn editor_getSize(
    _this: *mut std::ffi::c_void,
    width: *mut f64,
    height: *mut f64,
) -> Tresult {
    let editor = unsafe { &*(_this as *mut Vst3Editor) };
    unsafe {
        *width = editor.width;
        *height = editor.height;
    }
    Tresult::from(crate::vst3_ffi::kResultOk)
}

/// IPlugView: can resize (whether the editor supports resizing)
unsafe extern "C" fn editor_canResize(_this: *mut std::ffi::c_void) -> Tribool {
    crate::vst3_ffi::kTrue
}

/// IPlugView: check size constraint
unsafe extern "C" fn editor_checkSizeConstraint(
    _this: *mut std::ffi::c_void,
    _width: *mut f64,
    _height: *mut f64,
) -> Tresult {
    Tresult::from(crate::vst3_ffi::kResultOk)
}

/// IPlugView: wheel (mouse wheel input)
unsafe extern "C" fn editor_onWheel(_this: *mut std::ffi::c_void, _distance: f32) -> Tresult {
    Tresult::from(crate::vst3_ffi::kResultOk)
}

/// IPlugView: key down
unsafe extern "C" fn editor_onKeyDown(_this: *mut std::ffi::c_void, _key: i32) -> Tresult {
    Tresult::from(crate::vst3_ffi::kResultOk)
}

/// IPlugView: key up
unsafe extern "C" fn editor_onKeyUp(_this: *mut std::ffi::c_void, _key: i32) -> Tresult {
    Tresult::from(crate::vst3_ffi::kResultOk)
}

/// IPlugView: get platform type (return 0 for unknown/generic)
unsafe extern "C" fn editor_getPlatformType(_this: *mut std::ffi::c_void) -> i32 {
    0
}

/// IPlugView: handle platform-specific messages (e.g., HWND on Windows).
/// O host DAW entrega o HWND parent da janela do editor aqui; usamos esse
/// HWND para hospedar o WebView2 (frontend Svelte compartilhado).
unsafe extern "C" fn editor_onPlatformMessage(
    _this: *mut std::ffi::c_void,
    _message: i32,
    param: *mut std::ffi::c_void,
    _result: *mut i32,
) -> Tresult {
    let editor = unsafe { &mut *(_this as *mut Vst3Editor) };

    // Se ainda não inicializamos o WebView2 e recebemos um HWND parent válido,
    // criamos o host WebView2 nele.
    if editor.webview2.is_none() && !param.is_null() {
        let mut webview2 = WebView2HostState::new();
        match webview2.init(param) {
            Ok(()) => {
                info!(
                    "WebView2 inicializado no editor VST3 com HWND pai {:?}",
                    param
                );
                // Redimensiona para o tamanho atual do editor, se conhecido.
                let _ = webview2.resize(editor.width as u32, editor.height as u32);
                editor.webview2 = Some(webview2);
            }
            Err(e) => {
                eprintln!("Falha ao inicializar WebView2 no VST3: {e}");
            }
        }
    }

    Tresult::from(crate::vst3_ffi::kResultOk)
}

/// IPlugView: set stale flag (tell host whether the view needs redraw)
unsafe extern "C" fn editor_setStale(_this: *mut std::ffi::c_void, _stale: Tribool) -> Tresult {
    Tresult::from(crate::vst3_ffi::kResultOk)
}

/// IPlugView: collect dirty rects (for partial redraw optimization)
unsafe extern "C" fn editor_collectDirtyRects(
    _this: *mut std::ffi::c_void,
    _rects: *mut std::ffi::c_void,
) -> Tresult {
    Tresult::from(crate::vst3_ffi::kResultOk)
}

pub(crate) static EDITOR_IPLUGVIEW_VTABLE: crate::vst3_ffi::IPlugViewVtbl =
    crate::vst3_ffi::IPlugViewVtbl {
        plugin_base: &EDITOR_PLUGINBASE_VTABLE,
        setSize: editor_setSize,
        getSize: editor_getSize,
        canResize: editor_canResize,
        checkSizeConstraint: editor_checkSizeConstraint,
        onWheel: editor_onWheel,
        onKeyDown: editor_onKeyDown,
        onKeyUp: editor_onKeyUp,
        getPlatformType: editor_getPlatformType,
        onPlatformMessage: editor_onPlatformMessage,
        setStale: editor_setStale,
        collectDirtyRects: editor_collectDirtyRects,
    };

// ============================================================================
// Parameter value helpers for UI rendering
// ============================================================================

impl Vst3Editor {
    /// Get the current value of a parameter as a normalized 0.0-1.0 value
    pub fn param_normalized(&self, index: u32) -> f32 {
        self.instance.get_parameter(index)
    }

    /// Set a parameter value from UI interaction (lock-free)
    pub fn set_param_normalized(&self, index: u32, value: f32) {
        self.instance.set_parameter(index, value);
    }

    /// Get parameter name for display
    pub fn param_name(index: u32) -> &'static str {
        match index {
            0 => "Volume",
            1 => "Pan",
            2 => "Tune",
            3 => "Attack",
            4 => "Decay",
            5 => "Sustain",
            6 => "Release",
            _ => "",
        }
    }

    /// Get parameter min value
    pub fn param_min(index: u32) -> f32 {
        match index {
            0 => 0.0,
            1 => -1.0,
            2 => -1.0,
            3 => 0.0,
            4 => 0.0,
            5 => 0.0,
            6 => 0.0,
            _ => 0.0,
        }
    }

    /// Get parameter max value
    pub fn param_max(index: u32) -> f32 {
        match index {
            0 => 2.0,
            1 => 1.0,
            2 => 1.0,
            3 => 10.0,
            4 => 10.0,
            5 => 1.0,
            6 => 10.0,
            _ => 0.0,
        }
    }

    /// Get parameter default value
    pub fn param_default(index: u32) -> f32 {
        match index {
            0 => 1.0,
            1 => 0.0,
            2 => 0.0,
            3 => 0.01,
            4 => 0.1,
            5 => 0.7,
            6 => 0.2,
            _ => 0.0,
        }
    }

    /// Get the number of parameters
    pub fn param_count() -> u32 {
        7
    }

    /// Get articulation names for dropdown
    pub fn articulation_names() -> Vec<&'static str> {
        vec![
            "Sustain",
            "Staccato",
            "Legato",
            "Pizzicato",
            "Tremolo",
            "Marcato",
            "Spiccato",
            "Sforzando",
            "Harmonics",
        ]
    }

    /// Get the current articulation name from the engine
    pub fn current_articulation(&self) -> Option<String> {
        self.instance.get_articulation().map(|s| s.to_string())
    }

    /// Set the articulation (called from UI dropdown)
    pub fn set_articulation(&self, name: String) {
        self.instance.set_articulation(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vst3_editor_creates() {
        let instance = Arc::new(PluginInstance::new(44100, 512));
        let editor = Vst3Editor::new(instance.clone());
        assert_eq!(editor.width(), 400.0);
        assert_eq!(editor.height(), 300.0);
        assert!(editor.current_articulation().is_none());
    }

    #[test]
    fn vst3_editor_parameter_read_write() {
        let instance = Arc::new(PluginInstance::new(44100, 512));
        let editor = Vst3_editor_new(instance.clone());

        // Set volume via editor
        editor.set_param_normalized(0, 0.5);
        assert!((editor.param_normalized(0) - 0.5).abs() < f32::EPSILON);

        // Verify through engine
        assert!((instance.get_parameter(0) - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn vst3_editor_param_count() {
        assert_eq!(Vst3Editor::param_count(), 7);
    }

    #[test]
    fn vst3_editor_param_names() {
        assert_eq!(Vst3Editor::param_name(0), "Volume");
        assert_eq!(Vst3Editor::param_name(1), "Pan");
        assert_eq!(Vst3Editor::param_name(3), "Attack");
    }

    #[test]
    fn vst3_editor_articulation() {
        let instance = Arc::new(PluginInstance::new(44100, 512));
        let editor = Vst3Editor::new(instance.clone());

        editor.set_articulation("Staccato".to_string());
        assert_eq!(editor.current_articulation(), Some("Staccato".to_string()));
        assert_eq!(editor.current_articulation(), Some("Staccato".to_string()));
    }

    #[test]
    fn vst3_editor_articulation_names() {
        let names = Vst3Editor::articulation_names();
        assert!(!names.is_empty());
        assert_eq!(names[0], "Sustain");
        assert_eq!(names[1], "Staccato");
    }

    #[test]
    fn vst3_editor_param_ranges() {
        assert!((Vst3Editor::param_min(0) - 0.0).abs() < f32::EPSILON);
        assert!((Vst3Editor::param_max(0) - 2.0).abs() < f32::EPSILON);
        assert!((Vst3Editor::param_min(1) - (-1.0)).abs() < f32::EPSILON);
        assert!((Vst3Editor::param_max(1) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn vst3_editor_theme_toggle() {
        let instance = Arc::new(PluginInstance::new(44100, 512));
        let mut editor = Vst3Editor::new(instance);
        assert!(matches!(editor.theme().variant, ThemeVariant::Dark));

        editor.set_theme(Theme::light());
        assert!(matches!(editor.theme().variant, ThemeVariant::Light));
    }

    // Helper constructor for tests (avoids duplicating constructor logic)
    fn Vst3_editor_new(instance: Arc<PluginInstance>) -> Vst3Editor {
        Vst3Editor::new(instance)
    }
}
