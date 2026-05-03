use libloading::{Library, Symbol};
use std::ffi::c_void;
use std::path::Path;
use std::sync::Arc;
use parking_lot::Mutex;

#[repr(C)]
pub struct OpaqueNoiseReducer(c_void);

type FnCreate = unsafe extern "C" fn(sample_rate: i32, frame_size: i32) -> *mut OpaqueNoiseReducer;
type FnDestroy = unsafe extern "C" fn(*mut OpaqueNoiseReducer);
type FnSetEnabled = unsafe extern "C" fn(*mut OpaqueNoiseReducer, i32);
type FnIsEnabled = unsafe extern "C" fn(*mut OpaqueNoiseReducer) -> i32;
type FnSetStrength = unsafe extern "C" fn(*mut OpaqueNoiseReducer, f32);
type FnGetStrength = unsafe extern "C" fn(*mut OpaqueNoiseReducer) -> f32;
type FnProcessFloat = unsafe extern "C" fn(*mut OpaqueNoiseReducer, *mut f32, *mut f32, i32);
type FnProcessInt16 = unsafe extern "C" fn(*mut OpaqueNoiseReducer, *const i16, *mut i16, i32);
type FnEstimateNoise = unsafe extern "C" fn(*mut OpaqueNoiseReducer, *const f32, i32);

pub struct NoiseReducerApi {
    _lib: Library,
    create: Symbol<'static, FnCreate>,
    destroy: Symbol<'static, FnDestroy>,
    set_enabled: Symbol<'static, FnSetEnabled>,
    is_enabled: Symbol<'static, FnIsEnabled>,
    set_strength: Symbol<'static, FnSetStrength>,
    get_strength: Symbol<'static, FnGetStrength>,
    process_float: Symbol<'static, FnProcessFloat>,
    process_int16: Symbol<'static, FnProcessInt16>,
    estimate_noise: Symbol<'static, FnEstimateNoise>,
}

impl NoiseReducerApi {
    pub unsafe fn load<P: AsRef<Path>>(path: P) -> anyhow::Result<Self> {
        let lib = Library::new(path)?;
        
        let create: Symbol<FnCreate> = lib.get(b"noise_reducer_create\0")?;
        let destroy: Symbol<FnDestroy> = lib.get(b"noise_reducer_destroy\0")?;
        let set_enabled: Symbol<FnSetEnabled> = lib.get(b"noise_reducer_set_enabled\0")?;
        let is_enabled: Symbol<FnIsEnabled> = lib.get(b"noise_reducer_is_enabled\0")?;
        let set_strength: Symbol<FnSetStrength> = lib.get(b"noise_reducer_set_strength\0")?;
        let get_strength: Symbol<FnGetStrength> = lib.get(b"noise_reducer_get_strength\0")?;
        let process_float: Symbol<FnProcessFloat> = lib.get(b"noise_reducer_process_float\0")?;
        let process_int16: Symbol<FnProcessInt16> = lib.get(b"noise_reducer_process_int16\0")?;
        let estimate_noise: Symbol<FnEstimateNoise> = lib.get(b"noise_reducer_estimate_noise\0")?;
        
        Ok(Self {
            _lib: lib,
            create,
            destroy,
            set_enabled,
            is_enabled,
            set_strength,
            get_strength,
            process_float,
            process_int16,
            estimate_noise,
        })
    }
    
    pub fn create(&self, sample_rate: i32, frame_size: i32) -> *mut OpaqueNoiseReducer {
        unsafe { (self.create)(sample_rate, frame_size) }
    }
    
    pub fn destroy(&self, reducer: *mut OpaqueNoiseReducer) {
        unsafe { (self.destroy)(reducer) }
    }
    
    pub fn set_enabled(&self, reducer: *mut OpaqueNoiseReducer, enabled: bool) {
        unsafe { (self.set_enabled)(reducer, if enabled { 1 } else { 0 }) }
    }
    
    pub fn is_enabled(&self, reducer: *mut OpaqueNoiseReducer) -> bool {
        unsafe { (self.is_enabled)(reducer) != 0 }
    }
    
    pub fn set_strength(&self, reducer: *mut OpaqueNoiseReducer, strength: f32) {
        unsafe { (self.set_strength)(reducer, strength) }
    }
    
    pub fn get_strength(&self, reducer: *mut OpaqueNoiseReducer) -> f32 {
        unsafe { (self.get_strength)(reducer) }
    }
    
    pub fn process_float(&self, reducer: *mut OpaqueNoiseReducer, input: &mut [f32], output: &mut [f32]) {
        let samples = input.len().min(output.len()) as i32;
        unsafe {
            (self.process_float)(reducer, input.as_mut_ptr(), output.as_mut_ptr(), samples);
        }
    }
    
    pub fn process_int16(&self, reducer: *mut OpaqueNoiseReducer, input: &[i16], output: &mut [i16]) {
        let samples = input.len().min(output.len()) as i32;
        unsafe {
            (self.process_int16)(reducer, input.as_ptr(), output.as_mut_ptr(), samples);
        }
    }
    
    pub fn estimate_noise(&self, reducer: *mut OpaqueNoiseReducer, noise_frame: &[f32]) {
        unsafe {
            (self.estimate_noise)(reducer, noise_frame.as_ptr(), noise_frame.len() as i32);
        }
    }
}

pub struct NoiseReducer {
    api: Arc<NoiseReducerApi>,
    inner: *mut OpaqueNoiseReducer,
}

unsafe impl Send for NoiseReducer {}
unsafe impl Sync for NoiseReducer {}

impl NoiseReducer {
    pub fn new(api: Arc<NoiseReducerApi>, sample_rate: i32, frame_size: i32) -> Self {
        let inner = api.create(sample_rate, frame_size);
        Self { api, inner }
    }
    
    pub fn set_enabled(&self, enabled: bool) {
        self.api.set_enabled(self.inner, enabled);
    }
    
    pub fn is_enabled(&self) -> bool {
        self.api.is_enabled(self.inner)
    }
    
    pub fn set_strength(&self, strength: f32) {
        self.api.set_strength(self.inner, strength.clamp(0.0, 1.0));
    }
    
    pub fn get_strength(&self) -> f32 {
        self.api.get_strength(self.inner)
    }
    
    pub fn process_float(&self, input: &mut [f32], output: &mut [f32]) {
        self.api.process_float(self.inner, input, output);
    }
    
    pub fn process_int16(&self, input: &[i16], output: &mut [i16]) {
        self.api.process_int16(self.inner, input, output);
    }
    
    pub fn estimate_noise(&self, noise_frame: &[f32]) {
        self.api.estimate_noise(self.inner, noise_frame);
    }
}

impl Drop for NoiseReducer {
    fn drop(&mut self) {
        if !self.inner.is_null() {
            self.api.destroy(self.inner);
        }
    }
}
