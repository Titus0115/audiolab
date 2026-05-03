use crate::audio::{AudioCapture, AudioFrame, AudioConfig};
use crate::ffi::NoiseReducer;
use crossbeam_channel::{unbounded, Receiver, Sender};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;
use tokio_tungstenite::{accept_async, tungstenite::protocol::Message};
use futures_util::stream::StreamExt;
use futures_util::SinkExt;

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

enum AudioCommand {
    Start,
    Stop,
    SetNoiseReduction(bool),
    SetNoiseStrength(f32),
    GetStatus(tokio::sync::oneshot::Sender<AudioStatus>),
}

struct AudioStatus {
    is_recording: bool,
    noise_reduction_enabled: bool,
    noise_reduction_strength: f32,
}

struct AudioEngine {
    capture: AudioCapture,
    is_running: Arc<AtomicBool>,
    noise_enabled: Arc<AtomicBool>,
    noise_strength: Arc<parking_lot::RwLock<f32>>,
}

impl AudioEngine {
    fn new() -> Self {
        let config = AudioConfig {
            sample_rate: 44100,
            channels: 1,
            buffer_size: 1024,
        };
        
        let mut capture = AudioCapture::new(config);
        let reducer = NoiseReducer::new(44100, 1024);
        capture.set_noise_reducer(reducer);
        capture.set_noise_reduction_enabled(true);
        capture.set_noise_reduction_strength(0.8);
        
        let is_running = Arc::new(AtomicBool::new(false));
        let noise_enabled = Arc::new(AtomicBool::new(true));
        let noise_strength = Arc::new(parking_lot::RwLock::new(0.8));
        
        Self {
            capture,
            is_running,
            noise_enabled,
            noise_strength,
        }
    }
    
    fn start(&mut self) -> anyhow::Result<()> {
        self.capture.start()?;
        self.is_running.store(true, Ordering::Relaxed);
        Ok(())
    }
    
    fn stop(&mut self) {
        self.capture.stop();
        self.is_running.store(false, Ordering::Relaxed);
    }
    
    fn is_running(&self) -> bool {
        self.is_running.load(Ordering::Relaxed)
    }
    
    fn set_noise_reduction(&mut self, enabled: bool) {
        self.capture.set_noise_reduction_enabled(enabled);
        self.noise_enabled.store(enabled, Ordering::Relaxed);
    }
    
    fn is_noise_reduction_enabled(&self) -> bool {
        self.noise_enabled.load(Ordering::Relaxed)
    }
    
    fn set_noise_strength(&mut self, strength: f32) {
        self.capture.set_noise_reduction_strength(strength);
        *self.noise_strength.write() = strength;
    }
    
    fn get_noise_strength(&self) -> f32 {
        *self.noise_strength.read()
    }
    
    fn get_status(&self) -> AudioStatus {
        AudioStatus {
            is_recording: self.is_running(),
            noise_reduction_enabled: self.is_noise_reduction_enabled(),
            noise_reduction_strength: self.get_noise_strength(),
        }
    }
    
    fn frame_receiver(&mut self) -> Receiver<AudioFrame> {
        self.capture.frame_receiver()
    }
}

fn run_audio_thread(
    cmd_rx: Receiver<AudioCommand>,
    audio_broadcast: broadcast::Sender<IpcMessage>,
) {
    std::thread::spawn(move || {
        let mut engine = AudioEngine::new();
        let mut frame_receiver: Option<Receiver<AudioFrame>> = None;
        
        loop {
            if let Ok(cmd) = cmd_rx.try_recv() {
                match cmd {
                    AudioCommand::Start => {
                        if let Err(e) = engine.start() {
                            eprintln!("Failed to start audio: {}", e);
                        } else {
                            frame_receiver = Some(engine.frame_receiver());
                        }
                    }
                    AudioCommand::Stop => {
                        engine.stop();
                        frame_receiver = None;
                    }
                    AudioCommand::SetNoiseReduction(enabled) => {
                        engine.set_noise_reduction(enabled);
                    }
                    AudioCommand::SetNoiseStrength(strength) => {
                        engine.set_noise_strength(strength);
                    }
                    AudioCommand::GetStatus(tx) => {
                        let _ = tx.send(engine.get_status());
                    }
                }
            }
            
            if engine.is_running() {
                if let Some(rx) = &frame_receiver {
                    while let Ok(frame) = rx.try_recv() {
                        let msg = IpcMessage::AudioData {
                            samples: frame.samples,
                            sample_rate: frame.sample_rate,
                        };
                        let _ = audio_broadcast.send(msg);
                    }
                }
            }
            
            std::thread::sleep(Duration::from_millis(1));
        }
    });
}

pub struct IpcServer {
    cmd_tx: Sender<AudioCommand>,
    is_running: Arc<AtomicBool>,
    audio_broadcast: broadcast::Sender<IpcMessage>,
}

impl IpcServer {
    pub fn new() -> Self {
        let (audio_broadcast, _) = broadcast::channel(100);
        let (cmd_tx, cmd_rx) = unbounded();
        
        run_audio_thread(cmd_rx, audio_broadcast.clone());
        
        Self {
            cmd_tx,
            is_running: Arc::new(AtomicBool::new(false)),
            audio_broadcast,
        }
    }
    
    async fn get_status(&self) -> AudioStatus {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let _ = self.cmd_tx.send(AudioCommand::GetStatus(tx));
        rx.await.unwrap_or_else(|_| AudioStatus {
            is_recording: false,
            noise_reduction_enabled: true,
            noise_reduction_strength: 0.8,
        })
    }
    
    async fn handle_message(&self, msg: IpcMessage) -> IpcMessage {
        match msg {
            IpcMessage::StartRecording => {
                let _ = self.cmd_tx.send(AudioCommand::Start);
                tokio::time::sleep(Duration::from_millis(100)).await;
                let status = self.get_status().await;
                IpcMessage::StatusResponse {
                    is_recording: status.is_recording,
                    noise_reduction_enabled: status.noise_reduction_enabled,
                    noise_reduction_strength: status.noise_reduction_strength,
                }
            }
            IpcMessage::StopRecording => {
                let _ = self.cmd_tx.send(AudioCommand::Stop);
                tokio::time::sleep(Duration::from_millis(100)).await;
                let status = self.get_status().await;
                IpcMessage::StatusResponse {
                    is_recording: status.is_recording,
                    noise_reduction_enabled: status.noise_reduction_enabled,
                    noise_reduction_strength: status.noise_reduction_strength,
                }
            }
            IpcMessage::SetNoiseReduction { enabled } => {
                let _ = self.cmd_tx.send(AudioCommand::SetNoiseReduction(enabled));
                tokio::time::sleep(Duration::from_millis(50)).await;
                let status = self.get_status().await;
                IpcMessage::StatusResponse {
                    is_recording: status.is_recording,
                    noise_reduction_enabled: enabled,
                    noise_reduction_strength: status.noise_reduction_strength,
                }
            }
            IpcMessage::SetNoiseReductionStrength { strength } => {
                let clamped = strength.clamp(0.0, 1.0);
                let _ = self.cmd_tx.send(AudioCommand::SetNoiseStrength(clamped));
                tokio::time::sleep(Duration::from_millis(50)).await;
                let status = self.get_status().await;
                IpcMessage::StatusResponse {
                    is_recording: status.is_recording,
                    noise_reduction_enabled: status.noise_reduction_enabled,
                    noise_reduction_strength: clamped,
                }
            }
            IpcMessage::GetStatus => {
                let status = self.get_status().await;
                IpcMessage::StatusResponse {
                    is_recording: status.is_recording,
                    noise_reduction_enabled: status.noise_reduction_enabled,
                    noise_reduction_strength: status.noise_reduction_strength,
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
        
        let (mut write, mut read) = ws_stream.split();
        
        let mut broadcast_rx = self.audio_broadcast.subscribe();
        
        loop {
            tokio::select! {
                msg = broadcast_rx.recv() => {
                    if let Ok(msg) = msg {
                        if let Ok(json) = serde_json::to_string(&msg) {
                            if let Err(e) = write.send(Message::Text(json)).await {
                                eprintln!("Error sending audio data: {}", e);
                                break;
                            }
                        }
                    }
                }
                msg = read.next() => {
                    match msg {
                        Some(Ok(Message::Text(text))) => {
                            let response = match serde_json::from_str::<IpcMessage>(&text) {
                                Ok(parsed) => self.handle_message(parsed).await,
                                Err(e) => IpcMessage::Error {
                                    message: format!("Parse error: {}", e),
                                },
                            };
                            
                            if let Ok(json) = serde_json::to_string(&response) {
                                let _ = write.send(Message::Text(json)).await;
                            }
                        }
                        Some(Ok(Message::Close(_))) | None => break,
                        Some(Err(e)) => {
                            eprintln!("WebSocket error: {}", e);
                            break;
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    
    pub async fn run(&self, addr: &str) -> anyhow::Result<()> {
        let listener = TcpListener::bind(addr).await?;
        println!("AudioLab Backend Server");
        println!("Noise reduction: C++ static library linked");
        println!("IPC server listening on {}", addr);
        
        self.is_running.store(true, Ordering::Relaxed);
        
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
