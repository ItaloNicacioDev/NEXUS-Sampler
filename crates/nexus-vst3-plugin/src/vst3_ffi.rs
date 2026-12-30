//! VST3 COM-style interface definitions via FFI.
//!
//! The Steinberg VST3 SDK is not available offline, so we define the
//! COM interfaces manually. These match the VST3 v3.x ABI:
//! - All interfaces inherit from FUnknown (queryInterface, addRef, release)
//! - Interfaces use a vtable (pointer to function pointers)
//! - Base interface is referenced by pointer in derived vtables (COM-style)
//! - Strings are UTF-16 (TChar = u16)
//! - Three-character IDs (TUID) are 16-byte arrays
//!
//! This enables the plugin to be recognized by VST3 hosts that load via
//! GetPluginFactory and queryInterface.

use std::ffi::c_void;

/// VST3 result codes (tresult).
pub type Tresult = i32;

pub const kResultTrue: Tresult = 1;
pub const kResultFalse: Tresult = 0;
pub const kNotImplemented: Tresult = -2147483647;
pub const kInvalidArgument: Tresult = -2147483645;
pub const kNoInterface: Tresult = -2147483644;
pub const kOutOfMemory: Tresult = -2147483643;
pub const kResultOk: Tresult = kResultTrue;

/// VST3 boolean (tribool).
pub type Tribool = i32;
pub const kFalse: Tribool = 0;
pub const kTrue: Tribool = 1;
pub const kMaybe: Tribool = 2;

/// Three-character unique ID (TUID) — 16 bytes.
pub type FUID = [u8; 16];

/// VST3 class info structure (returned by IPluginFactory::getClassInfo).
#[repr(C)]
pub struct PClassInfo {
    pub class_id: FUID,
    pub cat_id: FUID,
    pub name: [u16; 64], // UTF-16
}

/// VST3 parameter info structure.
#[repr(C)]
pub struct ParamInfo {
    pub id: i32,
    pub step_count: i32,
    pub default_normalized_value: f64,
    pub unit_id: u32,
    pub flags: u32,
    pub title: [u16; 64],       // UTF-16
    pub short_title: [u16; 16], // UTF-16
    pub units: [u16; 16],       // UTF-16
}

/// FUnknown base interface vtable (COM-style).
#[repr(C)]
pub struct FUnknownVtbl {
    pub queryInterface: unsafe extern "C" fn(*mut c_void, *const FUID, *mut *mut c_void) -> Tresult,
    pub addRef: unsafe extern "C" fn(*mut c_void) -> u32,
    pub release: unsafe extern "C" fn(*mut c_void) -> u32,
}

unsafe impl Sync for FUnknownVtbl {}
unsafe impl Send for FUnknownVtbl {}

/// FUnknown base interface.
#[repr(C)]
pub struct FUnknown {
    pub vtable: *const FUnknownVtbl,
}

/// IPluginBase vtable (inherits FUnknown via pointer).
#[repr(C)]
pub struct IPluginBaseVtbl {
    pub unknown: *const FUnknownVtbl,
    pub getName: unsafe extern "C" fn(*mut c_void, *mut u16, u32) -> Tresult,
    pub getVendor: unsafe extern "C" fn(*mut c_void, *mut u16, u32) -> Tresult,
    pub getVersion: unsafe extern "C" fn(*mut c_void, *mut u16, u32) -> Tresult,
}

unsafe impl Sync for IPluginBaseVtbl {}
unsafe impl Send for IPluginBaseVtbl {}

/// IPluginBase interface.
#[repr(C)]
pub struct IPluginBase {
    pub vtable: *const IPluginBaseVtbl,
}

/// IAudioProcessor vtable (inherits IPluginBase via pointer).
#[repr(C)]
pub struct IAudioProcessorVtbl {
    pub plugin_base: *const IPluginBaseVtbl,
    pub setActive: unsafe extern "C" fn(*mut c_void, Tribool) -> Tresult,
    pub process: unsafe extern "C" fn(*mut c_void, *mut c_void) -> Tresult,
    pub setSampleRate: unsafe extern "C" fn(*mut c_void, f64) -> Tresult,
    pub setBlockSize: unsafe extern "C" fn(*mut c_void, i32) -> Tresult,
    pub canProcessSampleSize: unsafe extern "C" fn(*mut c_void, i32) -> Tresult,
    pub getTailSize: unsafe extern "C" fn(*mut c_void, *mut i32) -> Tresult,
    pub getNumParameters: unsafe extern "C" fn(*mut c_void) -> i32,
    pub getParameterInfo: unsafe extern "C" fn(*mut c_void, i32, *mut ParamInfo) -> Tresult,
    pub getParameterByName: unsafe extern "C" fn(*mut c_void, *const u16, *mut i32) -> Tresult,
    pub getParamStringByValue:
        unsafe extern "C" fn(*mut c_void, i32, f64, *mut u16, u32) -> Tresult,
    pub getParamValueByString:
        unsafe extern "C" fn(*mut c_void, i32, *const u16, *mut f64) -> Tresult,
    pub setParameterNormalized: unsafe extern "C" fn(*mut c_void, i32, f64) -> Tresult,
    pub getParameterNormalized: unsafe extern "C" fn(*mut c_void, i32) -> f64,
}

unsafe impl Sync for IAudioProcessorVtbl {}
unsafe impl Send for IAudioProcessorVtbl {}

/// IAudioProcessor interface.
#[repr(C)]
pub struct IAudioProcessor {
    pub vtable: *const IAudioProcessorVtbl,
}

/// IEditController vtable (inherits IPluginBase via pointer).
#[repr(C)]
pub struct IEditControllerVtbl {
    pub plugin_base: *const IPluginBaseVtbl,
    pub getParameterCount: unsafe extern "C" fn(*mut c_void) -> i32,
    pub getParameterInfo: unsafe extern "C" fn(*mut c_void, i32, *mut ParamInfo) -> Tresult,
    pub getParamStringByValue:
        unsafe extern "C" fn(*mut c_void, i32, f64, *mut u16, u32) -> Tresult,
    pub getParamValueByString:
        unsafe extern "C" fn(*mut c_void, i32, *const u16, *mut f64) -> Tresult,
    pub setParamNormalized: unsafe extern "C" fn(*mut c_void, i32, f64) -> Tresult,
    pub getParamNormalized: unsafe extern "C" fn(*mut c_void, i32) -> f64,
    pub setComponentState: unsafe extern "C" fn(*mut c_void, *mut c_void) -> Tresult,
    pub getComponentState: unsafe extern "C" fn(*mut c_void, *mut c_void) -> Tresult,
    pub setParamStringByValue:
        unsafe extern "C" fn(*mut c_void, i32, f64, *mut u16, u32) -> Tresult,
}

unsafe impl Sync for IEditControllerVtbl {}
unsafe impl Send for IEditControllerVtbl {}

/// IEditController interface.
#[repr(C)]
pub struct IEditController {
    pub vtable: *const IEditControllerVtbl,
}

/// IPlugView vtable (VST3 editor view interface).
#[repr(C)]
pub struct IPlugViewVtbl {
    pub plugin_base: *const IPluginBaseVtbl,
    pub setSize: unsafe extern "C" fn(*mut c_void, f64, f64) -> Tresult,
    pub getSize: unsafe extern "C" fn(*mut c_void, *mut f64, *mut f64) -> Tresult,
    pub canResize: unsafe extern "C" fn(*mut c_void) -> Tribool,
    pub checkSizeConstraint: unsafe extern "C" fn(*mut c_void, *mut f64, *mut f64) -> Tresult,
    pub onWheel: unsafe extern "C" fn(*mut c_void, f32) -> Tresult,
    pub onKeyDown: unsafe extern "C" fn(*mut c_void, i32) -> Tresult,
    pub onKeyUp: unsafe extern "C" fn(*mut c_void, i32) -> Tresult,
    pub getPlatformType: unsafe extern "C" fn(*mut c_void) -> i32,
    pub onPlatformMessage: unsafe extern "C" fn(*mut c_void, i32, *mut c_void, *mut i32) -> Tresult,
    pub setStale: unsafe extern "C" fn(*mut c_void, Tribool) -> Tresult,
    pub collectDirtyRects: unsafe extern "C" fn(*mut c_void, *mut c_void) -> Tresult,
}

unsafe impl Sync for IPlugViewVtbl {}
unsafe impl Send for IPlugViewVtbl {}

/// IPlugView interface.
#[repr(C)]
pub struct IPlugView {
    pub vtable: *const IPlugViewVtbl,
}

/// IPluginFactory vtable (inherits FUnknown via pointer).
#[repr(C)]
pub struct IPluginFactoryVtbl {
    pub unknown: *const FUnknownVtbl,
    pub countClasses: unsafe extern "C" fn(*mut c_void) -> i32,
    pub getClassInfo: unsafe extern "C" fn(*mut c_void, i32, *mut PClassInfo) -> Tresult,
    pub createInstance:
        unsafe extern "C" fn(*mut c_void, *const FUID, *const FUID, *mut *mut c_void) -> Tresult,
}

unsafe impl Sync for IPluginFactoryVtbl {}
unsafe impl Send for IPluginFactoryVtbl {}

/// IPluginFactory interface.
#[repr(C)]
pub struct IPluginFactory {
    pub vtable: *const IPluginFactoryVtbl,
}

// ============================================================================
// VST3 Class IDs (CIDs) — exactly 16 bytes each
// ============================================================================

/// Component class ID (processor) — NEXUS Sampler Processor.
pub const CLASS_ID_PROCESSOR: FUID = *b"NEXUSPROC01\0\0\0\0\0";

/// Controller class ID — NEXUS Sampler Controller.
pub const CLASS_ID_CONTROLLER: FUID = *b"NEXUSCTRL01\0\0\0\0\0";

/// Factory class ID.
pub const CLASS_ID_FACTORY: FUID = *b"NEXUSFACT01\0\0\0\0\0";

/// Component category: Instrument.
pub const CATEGORY_INSTRUMENT: FUID = *b"VST3Instrument\0\0";

// ============================================================================
// VST3 Entry Points
// ============================================================================
