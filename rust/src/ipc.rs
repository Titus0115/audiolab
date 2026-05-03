use crate::audio::{AudioCapture, AudioFrame};
use crate::ffi::{NoiseReducer, NoiseReducerApi};
use crossbeam_channel::{select, tick, Receiver};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, RwLock};
use tokio_tungstenite::{accept_async, tungstenite::protocol::Message};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IpcMessage {
    StartRecording,
    StopRecording,
    SetNoiseReduction { enabled: bool },
    SetNoiseReductionStrength { strength: f32 },
    GetStatus,
    
    StatusResponse {
        is_recording: bool,
        noise_reduction_enabled: bool,
        noise_reduction_strength: f32,
    },
    
    AudioData {
        samples: Vec<f32>,
        sample_rate: u32,
    },
    
    Error { message: String },
}

pub struct IpcServer {
    audio_capture: Arc<Mutex<AudioCapture>>,
    is_running: Arc<AtomicBool>,
    audio_broadcast: broadcast::Sender<IpcMessage>,
}

impl IpcServer {
    pub fn new(audio_capture: AudioCapture) -> Self {
        let (audio_broadcast, _) = broadcast::channel(100);
        
        Self {
            audio_capture: Arc::new(Mutex::new(audio_capture)),
            is_running: Arc::new(AtomicBool::new(false)),
            audio_broadcast,
        }
    }
    
    pub fn audio_broadcast(&self) -> broadcast::Sender<IpcMessage> {
        self.audio_broadcast.clone()
    }
    
    fn handle_message(&self, msg: IpcMessage) -> IpcMessage {
        let mut capture = self.audio_capture.lock();
        
        match msg {
            IpcMessage::StartRecording => {
                if let Err(e) = capture.start() {
                    IpcMessage::Error { message: e.to_string() }
                } else {
                    IpcMessage::StatusResponse {
                        is_recording: true,
                        noise_reduction_enabled: capture.is_noise_reduction_enabled(),
                        noise_reduction_strength: capture.get_noise_reduction_strength(),
                    }
                }
            }
            IpcMessage::StopRecording => {
                capture.stop();
                IpcMessage::StatusResponse {
                    is_recording: false,
                    noise_reduction_enabled: capture.is_noise_reduction_enabled(),
                    noise_reduction_strength: capture.get_noise_reduction_strength(),
                }
            }
            IpcMessage::SetNoiseReduction { enabled } => {
                capture.set_noise_reduction_enabled(enabled);
                IpcMessage::StatusResponse {
                    is_recording: capture.is_running(),
                    noise_reduction_enabled: enabled,
                    noise_reduction_strength: capture.get_noise_reduction_strength(),
                }
            }
            IpcMessage::SetNoiseReductionStrength { strength } => {
                capture.set_noise_reduction_strength(strength);
                IpcMessage::StatusResponse {
                    is_recording: capture.is_running(),
                    noise_reduction_enabled: capture.is_noise_reduction_enabled(),
                    noise_reduction_strength: strength.clamp(0.0, 1.0),
                }
            }
            IpcMessage::GetStatus => {
                IpcMessage::StatusResponse {
                    is_recording: capture.is_running(),
                    noise_reduction_enabled: capture.is_noise_reduction_enabled(),
                    noise_reduction_strength: capture.get_noise_reduction_strength(),
                }
            }
            _ => IpcMessage::Error {
                message: "Unknown message type".to_string(),
            },
        }
    }
    
    async fn handle_connection(&self, stream: TcpStream) {
        let ws_stream = match accept_async(stream).await {
            Ok(ws) => ws,
            Err(e) => {
                eprintln!("WebSocket handshake failed: {}", e);
                return;
            }
        };
        
        let (write, mut read) = ws_stream.split();
        let write = Arc::new(tokio::sync::Mutex::new(write));
        
        let mut broadcast_rx = self.audio_broadcast.subscribe();
        let write_clone = Arc::clone(&write);
        
        tokio::spawn(async move {
            while let Ok(msg) = broadcast_rx.recv().await {
                if let Ok(json) = serde_json::to_string(&msg) {
                    let mut w = write_clone.lock().await;
                    if let Err(e) = w.send(Message::Text(json)).await {
                        eprintln!("Error sending audio data: {}", e);
                        break;
                    }
                }
            }
        });
        
        while let Some(msg) = read.next().await {
            match msg {
                Ok(Message::Text(text)) => {
                    let response = match serde_json::from_str::<IpcMessage>(&text) {
                        Ok(parsed) => self.handle_message(parsed),
                        Err(e) => IpcMessage::Error {
                            message: format!("Parse error: {}", e),
                        },
                    };
                    
                    if let Ok(json) = serde_json::to_string(&response) {
                        let mut w = write.lock().await;
                        let _ = w.send(Message::Text(json)).await;
                    }
                }
                Ok(Message::Close(_)) => break,
                Err(e) => {
                    eprintln!("WebSocket error: {}", e);
                    break;
                }
                _ => {}
            }
        }
    }
    
    pub async fn run(&self, addr: &str) -> anyhow::Result<()> {
        let listener = TcpListener::bind(addr).await?;
        println!("IPC server listening on {}", addr);
        
        self.is_running.store(true, Ordering::Relaxed);
        
        let audio_capture = Arc::clone(&self.audio_capture);
        let audio_broadcast = self.audio_broadcast.clone();
        
        tokio::spawn(async move {
            let mut frame_receiver: Option<Receiver<AudioFrame>> = None;
            
            loop {
                tokio::time::sleep(Duration::from_millis(10)).await;
                
                let capture = audio_capture.lock();
                
                if capture.is_running() {
                    if frame_receiver.is_none() {
                        frame_receiver = Some(capture.frame_receiver());
                    }
                    
                    if let Some(receiver) = &frame_receiver {
                        while let Ok(frame) = receiver.try_recv() {
                            let msg = IpcMessage::AudioData {
                                samples: frame.samples,
                                sample_rate: frame.sample_rate,
                            };
                            let _ = audio_broadcast.send(msg);
                        }
                    }
                } else {
                    frame_receiver = None;
                }
            }
        });
        
        while self.is_running.load(Ordering::Relaxed) {
            match listener.accept().await {
                Ok((stream, _)) => {
                    self.handle_connection(stream).await;
                }
                Err(e) => {
                    eprintln!("Accept error: {}", e);
                }
            }
        }
        
        Ok(())
    }
    
    pub fn stop(&self) {
        self.is_running.store(false, Ordering::Relaxed);
    }
}

pub fn init_noise_reducer(lib_path: &std::path::Path) -> anyhow::Result<Arc<NoiseReducerApi>> {
    unsafe {
        let api = NoiseReducerApi::load(lib_path)?;
        Ok(Arc::new(api))
    }
}
