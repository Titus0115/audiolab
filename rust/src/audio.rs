use crate::ffi::NoiseReducer;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Stream, StreamConfig};
use crossbeam_channel::{unbounded, Receiver, Sender};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AudioFrame {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    pub timestamp: u64,
}

pub struct AudioConfig {
    pub sample_rate: u32,
    pub channels: u16,
    pub buffer_size: usize,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            sample_rate: 44100,
            channels: 1,
            buffer_size: 1024,
        }
    }
}

pub struct AudioCapture {
    config: AudioConfig,
    stream: Option<Stream>,
    is_running: Arc<AtomicBool>,
    frame_sender: Sender<AudioFrame>,
    noise_reducer: Option<Arc<Mutex<NoiseReducer>>>,
    noise_reduction_enabled: Arc<AtomicBool>,
    noise_reduction_strength: Arc<parking_lot::RwLock<f32>>,
}

impl AudioCapture {
    pub fn new(config: AudioConfig) -> Self {
        let (frame_sender, _) = unbounded();
        
        Self {
            config,
            stream: None,
            is_running: Arc::new(AtomicBool::new(false)),
            frame_sender,
            noise_reducer: None,
            noise_reduction_enabled: Arc::new(AtomicBool::new(true)),
            noise_reduction_strength: Arc::new(parking_lot::RwLock::new(0.8)),
        }
    }
    
    pub fn set_noise_reducer(&mut self, reducer: NoiseReducer) {
        self.noise_reducer = Some(Arc::new(Mutex::new(reducer)));
    }
    
    pub fn set_noise_reduction_enabled(&self, enabled: bool) {
        self.noise_reduction_enabled.store(enabled, Ordering::Relaxed);
        if let Some(reducer) = &self.noise_reducer {
            reducer.lock().set_enabled(enabled);
        }
    }
    
    pub fn is_noise_reduction_enabled(&self) -> bool {
        self.noise_reduction_enabled.load(Ordering::Relaxed)
    }
    
    pub fn set_noise_reduction_strength(&self, strength: f32) {
        *self.noise_reduction_strength.write() = strength.clamp(0.0, 1.0);
        if let Some(reducer) = &self.noise_reducer {
            reducer.lock().set_strength(strength);
        }
    }
    
    pub fn get_noise_reduction_strength(&self) -> f32 {
        *self.noise_reduction_strength.read()
    }
    
    pub fn frame_receiver(&mut self) -> Receiver<AudioFrame> {
        let (sender, receiver) = unbounded();
        self.frame_sender = sender;
        receiver
    }
    
    pub fn start(&mut self) -> anyhow::Result<()> {
        if self.is_running.load(Ordering::Relaxed) {
            return Ok(());
        }
        
        let host = cpal::default_host();
        let device = host.default_input_device()
            .ok_or_else(|| anyhow::anyhow!("No input audio device found"))?;
        
        let config: StreamConfig = StreamConfig {
            channels: self.config.channels,
            sample_rate: cpal::SampleRate(self.config.sample_rate),
            buffer_size: cpal::BufferSize::Default,
        };
        
        let (frame_sender, _) = unbounded();
        self.frame_sender = frame_sender.clone();
        
        let is_running = self.is_running.clone();
        let noise_reducer = self.noise_reducer.clone();
        let noise_reduction_enabled = self.noise_reduction_enabled.clone();
        let sample_rate = self.config.sample_rate;
        let buffer_size = self.config.buffer_size;
        
        let mut sample_buffer: Vec<f32> = Vec::with_capacity(buffer_size);
        let mut frame_counter: u64 = 0;
        
        let err_fn = |err| eprintln!("Audio stream error: {}", err);
        
        let stream = device.build_input_stream(
            &config,
            move |data: &[f32], _: &cpal::InputCallbackInfo| {
                if !is_running.load(Ordering::Relaxed) {
                    return;
                }
                
                sample_buffer.extend_from_slice(data);
                
                while sample_buffer.len() >= buffer_size {
                    let mut frame: Vec<f32> = sample_buffer.drain(..buffer_size).collect();
                    
                    if noise_reduction_enabled.load(Ordering::Relaxed) {
                        if let Some(reducer) = &noise_reducer {
                            let mut output = vec![0.0; frame.len()];
                            reducer.lock().process_float(&mut frame, &mut output);
                            frame = output;
                        }
                    }
                    
                    let audio_frame = AudioFrame {
                        samples: frame,
                        sample_rate,
                        timestamp: frame_counter,
                    };
                    
                    let _ = frame_sender.try_send(audio_frame);
                    frame_counter += 1;
                }
            },
            err_fn,
            Some(Duration::from_secs(2)),
        )?;
        
        stream.play()?;
        self.stream = Some(stream);
        self.is_running.store(true, Ordering::Relaxed);
        
        Ok(())
    }
    
    pub fn stop(&mut self) {
        self.is_running.store(false, Ordering::Relaxed);
        self.stream.take();
    }
    
    pub fn is_running(&self) -> bool {
        self.is_running.load(Ordering::Relaxed)
    }
}
