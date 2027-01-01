//! VST3 plugin implementation — processor, controller, and factory.
//!
//! Implements Steinberg VST3 COM-style interfaces:
//! - IPluginFactory: creates processor and controller instances
//! - IAudioProcessor: audio processing (the actual sampler engine)
//! - IEditController: parameters, state, automation
//!
//! All audio processing delegates to `nexus_sample_engine::SampleEngine`.
//! The audio thread remains lock-free: AtomicF32 parameters, pre-allocated
//! buffers, no disk I/O, no allocations during process().

use crate::vst3_ffi::{
    kFalse, kInvalidArgument, kNoInterface, kNotImplemented, kResultFalse, kResultOk, kResultTrue,
    kTrue, FUnknownVtbl, IAudioProcessor, IAudioProcessorVtbl, IEditController,
    IEditControllerVtbl, IPluginBase, IPluginBaseVtbl, IPluginFactory, IPluginFactoryVtbl,
    PClassInfo, ParamInfo, Tresult, Tribool, CATEGORY_INSTRUMENT, CLASS_ID_CONTROLLER,
    CLASS_ID_FACTORY, CLASS_ID_PROCESSOR,
};
use crate::{PluginInstance, Sample, PLUGIN_NAME, PLUGIN_VENDOR, PLUGIN_VERSION};
use std::sync::atomic::{AtomicU32, Ordering};

// ============================================================================
// Stereo output bus
// ============================================================================

/// Stereo output bus with independent gain, mute, solo, and routing.
///
/// Each bus receives a copy of the processed audio and can be independently
/// controlled. The main bus (index 0) is always the primary output.
#[derive(Debug)]
pub struct StereoBus {
    /// Bus name for display in DAW
    pub name: String,
    /// Output gain (0.0 = silence, 1.0 = unity, >1.0 = boost)
    pub gain: atomic_float::AtomicF32,
    /// Mute the bus output
    pub mute: atomic_float::AtomicF32, // 0.0 = off, 1.0 = on
    /// Solo the bus (mutes all other buses)
    pub solo: atomic_float::AtomicF32, // 0.0 = off, 1.0 = on
    /// Route this bus to the main output (bus 0)
    pub route_to_main: atomic_float::AtomicF32, // 0.0 = off, 1.0 = on
    /// Pre-allocated buffer for this bus
    buffer: Vec<Sample>,
}

impl StereoBus {
    pub fn new(name: &str, buffer_size: usize) -> Self {
        Self {
            name: name.to_string(),
            gain: atomic_float::AtomicF32::new(1.0),
            mute: atomic_float::AtomicF32::new(0.0),
            solo: atomic_float::AtomicF32::new(0.0),
            route_to_main: atomic_float::AtomicF32::new(1.0),
            buffer: vec![0.0; buffer_size],
        }
    }

    pub fn gain_value(&self) -> f32 {
        self.gain.load(Ordering::Relaxed)
    }

    pub fn set_gain(&self, value: f32) {
        self.gain.store(value, Ordering::Relaxed);
    }

    pub fn is_muted(&self) -> bool {
        self.mute.load(Ordering::Relaxed) > 0.5
    }

    pub fn set_mute(&self, muted: bool) {
        self.mute
            .store(if muted { 1.0 } else { 0.0 }, Ordering::Relaxed);
    }

    pub fn is_soloed(&self) -> bool {
        self.solo.load(Ordering::Relaxed) > 0.5
    }

    pub fn set_solo(&self, soloed: bool) {
        self.solo
            .store(if soloed { 1.0 } else { 0.0 }, Ordering::Relaxed);
    }

    pub fn is_routed_to_main(&self) -> bool {
        self.route_to_main.load(Ordering::Relaxed) > 0.5
    }

    pub fn set_route_to_main(&self, route: bool) {
        self.route_to_main
            .store(if route { 1.0 } else { 0.0 }, Ordering::Relaxed);
    }
}

// ============================================================================
// Processor (IAudioProcessor) Implementation
// ============================================================================

/// The audio processor — runs inside the host's audio thread.
pub struct NexusProcessor {
    instance: PluginInstance,
    ref_count: AtomicU32,
}

impl NexusProcessor {
    pub fn new(sample_rate: u32, buffer_size: usize) -> Self {
        Self {
            instance: PluginInstance::new(sample_rate, buffer_size),
            ref_count: AtomicU32::new(1),
        }
    }

    pub fn as_iaudioprocessor_ptr(&self) -> *mut IAudioProcessor {
        self as *const NexusProcessor as *mut IAudioProcessor
    }
}

// FUnknown methods for processor
unsafe extern "C" fn proc_queryInterface(
    _this: *mut std::ffi::c_void,
    _iid: *const crate::vst3_ffi::FUID,
    _out: *mut *mut std::ffi::c_void,
) -> Tresult {
    kNoInterface
}

unsafe extern "C" fn proc_addRef(this: *mut std::ffi::c_void) -> u32 {
    let proc = unsafe { &mut *(this as *mut NexusProcessor) };
    proc.ref_count
        .fetch_add(1, Ordering::Relaxed)
        .wrapping_add(1)
}

unsafe extern "C" fn proc_release(this: *mut std::ffi::c_void) -> u32 {
    let proc = unsafe { &mut *(this as *mut NexusProcessor) };
    let count = proc
        .ref_count
        .fetch_sub(1, Ordering::Relaxed)
        .wrapping_sub(1);
    if count == 0 {
        unsafe {
            let _ = Box::from_raw(this as *mut NexusProcessor);
        }
    }
    count
}

pub(crate) static PROC_FUNKNOWN_VTABLE: FUnknownVtbl = FUnknownVtbl {
    queryInterface: proc_queryInterface,
    addRef: proc_addRef,
    release: proc_release,
};

// IPluginBase methods for processor
unsafe extern "C" fn proc_getName(
    _this: *mut std::ffi::c_void,
    name: *mut u16,
    max_size: u32,
) -> Tresult {
    let name_str = PLUGIN_NAME;
    let bytes: Vec<u16> = name_str.encode_utf16().collect();
    let len = bytes.len().min(max_size as usize);
    if len > 0 {
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), name, len);
        }
    }
    kResultOk
}

unsafe extern "C" fn proc_getVendor(
    _this: *mut std::ffi::c_void,
    name: *mut u16,
    max_size: u32,
) -> Tresult {
    let vendor = PLUGIN_VENDOR;
    let bytes: Vec<u16> = vendor.encode_utf16().collect();
    let len = bytes.len().min(max_size as usize);
    if len > 0 {
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), name, len);
        }
    }
    kResultOk
}

unsafe extern "C" fn proc_getVersion(
    _this: *mut std::ffi::c_void,
    version: *mut u16,
    max_size: u32,
) -> Tresult {
    let ver = PLUGIN_VERSION;
    let bytes: Vec<u16> = ver.encode_utf16().collect();
    let len = bytes.len().min(max_size as usize);
    if len > 0 {
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), version, len);
        }
    }
    kResultOk
}

pub(crate) static PROC_PLUGINBASE_VTABLE: IPluginBaseVtbl = IPluginBaseVtbl {
    unknown: &PROC_FUNKNOWN_VTABLE,
    getName: proc_getName,
    getVendor: proc_getVendor,
    getVersion: proc_getVersion,
};

// IAudioProcessor methods for processor
unsafe extern "C" fn proc_setActive(_this: *mut std::ffi::c_void, state: Tribool) -> Tresult {
    let proc = unsafe { &mut *(_this as *mut NexusProcessor) };
    proc.instance.set_active(state == kTrue);
    kResultOk
}

unsafe extern "C" fn proc_process(
    _this: *mut std::ffi::c_void,
    _data: *mut std::ffi::c_void,
) -> Tresult {
    // VST3 process data — in a full implementation, parse ProcessData struct
    // to get input/output buffers. For now, return ok.
    kResultOk
}

unsafe extern "C" fn proc_setSampleRate(_this: *mut std::ffi::c_void, rate: f64) -> Tresult {
    let proc = unsafe { &mut *(_this as *mut NexusProcessor) };
    proc.instance.set_sample_rate(rate);
    kResultOk
}

unsafe extern "C" fn proc_setBlockSize(_this: *mut std::ffi::c_void, size: i32) -> Tresult {
    let proc = unsafe { &mut *(_this as *mut NexusProcessor) };
    proc.instance.set_block_size(size as u32);
    kResultOk
}

unsafe extern "C" fn proc_canProcessSampleSize(
    _this: *mut std::ffi::c_void,
    _size: i32,
) -> Tresult {
    kResultTrue
}

unsafe extern "C" fn proc_getTailSize(_this: *mut std::ffi::c_void, _size: *mut i32) -> Tresult {
    kResultOk
}

unsafe extern "C" fn proc_getNumParameters(_this: *mut std::ffi::c_void) -> i32 {
    crate::PluginParams::num_params() as i32
}

unsafe extern "C" fn proc_getParameterInfo(
    _this: *mut std::ffi::c_void,
    index: i32,
    info: *mut ParamInfo,
) -> Tresult {
    if info.is_null() {
        return kInvalidArgument;
    }
    let params = crate::PluginParams::default();
    let name = params.param_name(index as usize);
    let bytes: Vec<u16> = name.encode_utf16().collect();
    let title_len = bytes.len().min(63);
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), (*info).title.as_mut_ptr(), title_len);
        (*info).id = index;
        (*info).step_count = 0;
        (*info).default_normalized_value = params.param_default(index as usize) as f64;
        (*info).unit_id = 0;
        (*info).flags = 0;
    }
    kResultOk
}

unsafe extern "C" fn proc_getParameterByName(
    _this: *mut std::ffi::c_void,
    _name: *const u16,
    _id: *mut i32,
) -> Tresult {
    kNotImplemented
}

unsafe extern "C" fn proc_getParamStringByValue(
    _this: *mut std::ffi::c_void,
    _id: i32,
    _value: f64,
    _string: *mut u16,
    _max_size: u32,
) -> Tresult {
    kNotImplemented
}

unsafe extern "C" fn proc_getParamValueByString(
    _this: *mut std::ffi::c_void,
    _id: i32,
    _string: *const u16,
    _value: *mut f64,
) -> Tresult {
    kNotImplemented
}

unsafe extern "C" fn proc_setParameterNormalized(
    _this: *mut std::ffi::c_void,
    id: i32,
    value: f64,
) -> Tresult {
    let proc = unsafe { &mut *(_this as *mut NexusProcessor) };
    proc.instance.set_parameter(id as u32, value as f32);
    kResultOk
}

unsafe extern "C" fn proc_getParameterNormalized(_this: *mut std::ffi::c_void, id: i32) -> f64 {
    let proc = unsafe { &*(_this as *mut NexusProcessor) };
    proc.instance.get_parameter(id as u32) as f64
}

pub(crate) static PROC_AUDIOPROCESSOR_VTABLE: IAudioProcessorVtbl = IAudioProcessorVtbl {
    plugin_base: &PROC_PLUGINBASE_VTABLE,
    setActive: proc_setActive,
    process: proc_process,
    setSampleRate: proc_setSampleRate,
    setBlockSize: proc_setBlockSize,
    canProcessSampleSize: proc_canProcessSampleSize,
    getTailSize: proc_getTailSize,
    getNumParameters: proc_getNumParameters,
    getParameterInfo: proc_getParameterInfo,
    getParameterByName: proc_getParameterByName,
    getParamStringByValue: proc_getParamStringByValue,
    getParamValueByString: proc_getParamValueByString,
    setParameterNormalized: proc_setParameterNormalized,
    getParameterNormalized: proc_getParameterNormalized,
};

// ============================================================================
// Controller (IEditController) Implementation
// ============================================================================

/// The controller — handles parameters, state, and host communication.
pub struct NexusController {
    instance: PluginInstance,
    ref_count: AtomicU32,
}

impl NexusController {
    pub fn new(sample_rate: u32, buffer_size: usize) -> Self {
        Self {
            instance: PluginInstance::new(sample_rate, buffer_size),
            ref_count: AtomicU32::new(1),
        }
    }

    pub fn as_ieditcontroller_ptr(&self) -> *mut IEditController {
        self as *const NexusController as *mut IEditController
    }
}

// FUnknown methods for controller
unsafe extern "C" fn ctrl_queryInterface(
    _this: *mut std::ffi::c_void,
    _iid: *const crate::vst3_ffi::FUID,
    _out: *mut *mut std::ffi::c_void,
) -> Tresult {
    kNoInterface
}

unsafe extern "C" fn ctrl_addRef(this: *mut std::ffi::c_void) -> u32 {
    let ctrl = unsafe { &mut *(this as *mut NexusController) };
    ctrl.ref_count
        .fetch_add(1, Ordering::Relaxed)
        .wrapping_add(1)
}

unsafe extern "C" fn ctrl_release(this: *mut std::ffi::c_void) -> u32 {
    let ctrl = unsafe { &mut *(this as *mut NexusController) };
    let count = ctrl
        .ref_count
        .fetch_sub(1, Ordering::Relaxed)
        .wrapping_sub(1);
    if count == 0 {
        unsafe {
            let _ = Box::from_raw(this as *mut NexusController);
        }
    }
    count
}

pub(crate) static CTRL_FUNKNOWN_VTABLE: FUnknownVtbl = FUnknownVtbl {
    queryInterface: ctrl_queryInterface,
    addRef: ctrl_addRef,
    release: ctrl_release,
};

// IPluginBase methods for controller
unsafe extern "C" fn ctrl_getName(
    _this: *mut std::ffi::c_void,
    name: *mut u16,
    max_size: u32,
) -> Tresult {
    let name_str = PLUGIN_NAME;
    let bytes: Vec<u16> = name_str.encode_utf16().collect();
    let len = bytes.len().min(max_size as usize);
    if len > 0 {
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), name, len);
        }
    }
    kResultOk
}

unsafe extern "C" fn ctrl_getVendor(
    _this: *mut std::ffi::c_void,
    name: *mut u16,
    max_size: u32,
) -> Tresult {
    let vendor = PLUGIN_VENDOR;
    let bytes: Vec<u16> = vendor.encode_utf16().collect();
    let len = bytes.len().min(max_size as usize);
    if len > 0 {
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), name, len);
        }
    }
    kResultOk
}

unsafe extern "C" fn ctrl_getVersion(
    _this: *mut std::ffi::c_void,
    version: *mut u16,
    max_size: u32,
) -> Tresult {
    let ver = PLUGIN_VERSION;
    let bytes: Vec<u16> = ver.encode_utf16().collect();
    let len = bytes.len().min(max_size as usize);
    if len > 0 {
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), version, len);
        }
    }
    kResultOk
}

pub(crate) static CTRL_PLUGINBASE_VTABLE: IPluginBaseVtbl = IPluginBaseVtbl {
    unknown: &CTRL_FUNKNOWN_VTABLE,
    getName: ctrl_getName,
    getVendor: ctrl_getVendor,
    getVersion: ctrl_getVersion,
};

// IEditController methods for controller
unsafe extern "C" fn ctrl_getParameterCount(_this: *mut std::ffi::c_void) -> i32 {
    crate::PluginParams::num_params() as i32
}

unsafe extern "C" fn ctrl_getParameterInfo(
    _this: *mut std::ffi::c_void,
    index: i32,
    info: *mut ParamInfo,
) -> Tresult {
    if info.is_null() {
        return kInvalidArgument;
    }
    let params = crate::PluginParams::default();
    let name = params.param_name(index as usize);
    let bytes: Vec<u16> = name.encode_utf16().collect();
    let title_len = bytes.len().min(63);
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), (*info).title.as_mut_ptr(), title_len);
        (*info).id = index;
        (*info).step_count = 0;
        (*info).default_normalized_value = params.param_default(index as usize) as f64;
        (*info).unit_id = 0;
        (*info).flags = 0;
    }
    kResultOk
}

unsafe extern "C" fn ctrl_getParamStringByValue(
    _this: *mut std::ffi::c_void,
    _id: i32,
    _value: f64,
    _string: *mut u16,
    _max_size: u32,
) -> Tresult {
    kNotImplemented
}

unsafe extern "C" fn ctrl_getParamValueByString(
    _this: *mut std::ffi::c_void,
    _id: i32,
    _string: *const u16,
    _value: *mut f64,
) -> Tresult {
    kNotImplemented
}

unsafe extern "C" fn ctrl_setParamNormalized(
    _this: *mut std::ffi::c_void,
    id: i32,
    value: f64,
) -> Tresult {
    let ctrl = unsafe { &mut *(_this as *mut NexusController) };
    ctrl.instance.set_parameter(id as u32, value as f32);
    kResultOk
}

unsafe extern "C" fn ctrl_getParamNormalized(_this: *mut std::ffi::c_void, id: i32) -> f64 {
    let ctrl = unsafe { &*(_this as *mut NexusController) };
    ctrl.instance.get_parameter(id as u32) as f64
}

unsafe extern "C" fn ctrl_setComponentState(
    _this: *mut std::ffi::c_void,
    _state: *mut std::ffi::c_void,
) -> Tresult {
    kNotImplemented
}

unsafe extern "C" fn ctrl_getComponentState(
    _this: *mut std::ffi::c_void,
    _state: *mut std::ffi::c_void,
) -> Tresult {
    kNotImplemented
}

unsafe extern "C" fn ctrl_setParamStringByValue(
    _this: *mut std::ffi::c_void,
    _id: i32,
    _value: f64,
    _string: *mut u16,
    _max_size: u32,
) -> Tresult {
    kNotImplemented
}

pub(crate) static CTRL_EDITCONTROLLER_VTABLE: IEditControllerVtbl = IEditControllerVtbl {
    plugin_base: &CTRL_PLUGINBASE_VTABLE,
    getParameterCount: ctrl_getParameterCount,
    getParameterInfo: ctrl_getParameterInfo,
    getParamStringByValue: ctrl_getParamStringByValue,
    getParamValueByString: ctrl_getParamValueByString,
    setParamNormalized: ctrl_setParamNormalized,
    getParamNormalized: ctrl_getParamNormalized,
    setComponentState: ctrl_setComponentState,
    getComponentState: ctrl_getComponentState,
    setParamStringByValue: ctrl_setParamStringByValue,
};

// ============================================================================
// PluginFactory Implementation
// ============================================================================

/// Plugin factory — creates processor and controller instances.
pub struct PluginFactory {
    pub(crate) ref_count: std::sync::atomic::AtomicU32,
}

impl PluginFactory {
    pub fn new() -> Self {
        Self {
            ref_count: std::sync::atomic::AtomicU32::new(1),
        }
    }

    pub fn as_ipluginfactory_ptr(&self) -> *mut IPluginFactory {
        self as *const PluginFactory as *mut IPluginFactory
    }
}

// FUnknown methods for factory
unsafe extern "C" fn factory_queryInterface(
    _this: *mut std::ffi::c_void,
    _iid: *const crate::vst3_ffi::FUID,
    _out: *mut *mut std::ffi::c_void,
) -> Tresult {
    kNoInterface
}

unsafe extern "C" fn factory_addRef(this: *mut std::ffi::c_void) -> u32 {
    let factory = unsafe { &mut *(this as *mut PluginFactory) };
    factory
        .ref_count
        .fetch_add(1, Ordering::Relaxed)
        .wrapping_add(1)
}

unsafe extern "C" fn factory_release(this: *mut std::ffi::c_void) -> u32 {
    let factory = unsafe { &mut *(this as *mut PluginFactory) };
    let count = factory
        .ref_count
        .fetch_sub(1, Ordering::Relaxed)
        .wrapping_sub(1);
    if count == 0 {
        unsafe {
            let _ = Box::from_raw(this as *mut PluginFactory);
        }
    }
    count
}

pub(crate) static FACTORY_FUNKNOWN_VTABLE: FUnknownVtbl = FUnknownVtbl {
    queryInterface: factory_queryInterface,
    addRef: factory_addRef,
    release: factory_release,
};

unsafe extern "C" fn factory_countClasses(_this: *mut std::ffi::c_void) -> i32 {
    2 // processor + controller
}

unsafe extern "C" fn factory_getClassInfo(
    _this: *mut std::ffi::c_void,
    index: i32,
    info: *mut PClassInfo,
) -> Tresult {
    if info.is_null() {
        return kInvalidArgument;
    }
    match index {
        0 => {
            unsafe {
                (*info).class_id = CLASS_ID_PROCESSOR;
                (*info).cat_id = CATEGORY_INSTRUMENT;
                let name = b"NEXUS Sampler Processor\0";
                let utf16: Vec<u16> = name.iter().map(|&b| b as u16).collect();
                let len = utf16.len().min(63);
                std::ptr::copy_nonoverlapping(utf16.as_ptr(), (*info).name.as_mut_ptr(), len);
            }
            kResultOk
        }
        1 => {
            unsafe {
                (*info).class_id = CLASS_ID_CONTROLLER;
                (*info).cat_id = CLASS_ID_FACTORY;
                let name = b"NEXUS Sampler Controller\0";
                let utf16: Vec<u16> = name.iter().map(|&b| b as u16).collect();
                let len = utf16.len().min(63);
                std::ptr::copy_nonoverlapping(utf16.as_ptr(), (*info).name.as_mut_ptr(), len);
            }
            kResultOk
        }
        _ => kInvalidArgument,
    }
}

unsafe extern "C" fn factory_createInstance(
    _this: *mut std::ffi::c_void,
    class_id: *const crate::vst3_ffi::FUID,
    iid: *const crate::vst3_ffi::FUID,
    out: *mut *mut std::ffi::c_void,
) -> Tresult {
    if out.is_null() {
        return kInvalidArgument;
    }

    unsafe {
        let cid = *class_id;
        let _iid_val = *iid;

        if cid == CLASS_ID_PROCESSOR {
            let proc = Box::new(NexusProcessor::new(44100, 512));
            let ptr = Box::into_raw(proc) as *mut IAudioProcessor;
            (*ptr).vtable = &PROC_AUDIOPROCESSOR_VTABLE;
            *out = ptr as *mut std::ffi::c_void;
            return kResultOk;
        }

        if cid == CLASS_ID_CONTROLLER {
            let ctrl = Box::new(NexusController::new(44100, 512));
            let ptr = Box::into_raw(ctrl) as *mut IEditController;
            (*ptr).vtable = &CTRL_EDITCONTROLLER_VTABLE;
            *out = ptr as *mut std::ffi::c_void;
            return kResultOk;
        }
    }

    kNoInterface
}

pub(crate) static FACTORY_VTABLE: IPluginFactoryVtbl = IPluginFactoryVtbl {
    unknown: &FACTORY_FUNKNOWN_VTABLE,
    countClasses: factory_countClasses,
    getClassInfo: factory_getClassInfo,
    createInstance: factory_createInstance,
};
