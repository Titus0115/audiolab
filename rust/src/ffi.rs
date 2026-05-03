use std::ffi::c_void;

#[repr(C)]
pub struct OpaqueNoiseReducer(c_void);

#[link(name = "noise_reduction", kind = "static")]
extern "C" {
    fn noise_reducer_create(sample_rate: i32, frame_size: i32) -> *mut OpaqueNoiseReducer;
    fn noise_reducer_destroy(reducer: *mut OpaqueNoiseReducer);
    fn noise_reducer_set_enabled(reducer: *mut OpaqueNoiseReducer, enabled: i32);
    fn noise_reducer_is_enabled(reducer: *mut OpaqueNoiseReducer) -> i32;
    fn noise_reducer_set_strength(reducer: *mut OpaqueNoiseReducer, strength: f32);
    fn noise_reducer_get_strength(reducer: *mut OpaqueNoiseReducer) -> f32;
    fn noise_reducer_process_float(reducer: *mut OpaqueNoiseReducer, input: *mut f32, output: *mut f32, samples: i32);
    fn noise_reducer_process_int16(reducer: *mut OpaqueNoiseReducer, input: *const i16, output: *mut i16, samples: i32);
    fn noise_reducer_estimate_noise(reducer: *mut OpaqueNoiseReducer, noise_frame: *const f32, samples: i32);
}

pub struct NoiseReducer {
    inner: *mut OpaqueNoiseReducer,
}

unsafe impl Send for NoiseReducer {}
unsafe impl Sync for NoiseReducer {}

impl NoiseReducer {
    pub fn new(sample_rate: i32, frame_size: i32) -> Self {
        let inner = unsafe { noise_reducer_create(sample_rate, frame_size) };
        Self { inner }
    }
    
    pub fn set_enabled(&self, enabled: bool) {
        unsafe { noise_reducer_set_enabled(self.inner, if enabled { 1 } else { 0 }) }
    }
    
    pub fn is_enabled(&self) -> bool {
        unsafe { noise_reducer_is_enabled(self.inner) != 0 }
    }
    
    pub fn set_strength(&self, strength: f32) {
        unsafe { noise_reducer_set_strength(self.inner, strength.clamp(0.0, 1.0)) }
    }
    
    pub fn get_strength(&self) -> f32 {
        unsafe { noise_reducer_get_strength(self.inner) }
    }
    
    pub fn process_float(&self, input: &mut [f32], output: &mut [f32]) {
        let samples = input.len().min(output.len()) as i32;
        unsafe {
            noise_reducer_process_float(self.inner, input.as_mut_ptr(), output.as_mut_ptr(), samples);
        }
    }
    
    pub fn process_int16(&self, input: &[i16], output: &mut [i16]) {
        let samples = input.len().min(output.len()) as i32;
        unsafe {
            noise_reducer_process_int16(self.inner, input.as_ptr(), output.as_mut_ptr(), samples);
        }
    }
    
    pub fn estimate_noise(&self, noise_frame: &[f32]) {
        unsafe {
            noise_reducer_estimate_noise(self.inner, noise_frame.as_ptr(), noise_frame.len() as i32);
        }
    }
}

impl Drop for NoiseReducer {
    fn drop(&mut self) {
        if !self.inner.is_null() {
            unsafe { noise_reducer_destroy(self.inner) }
        }
    }
}
