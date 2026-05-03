use audiolab_backend::{init_noise_reducer, AudioCapture, AudioConfig, IpcServer, NoiseReducer};
use std::path::PathBuf;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    
    let exe_dir = std::env::current_exe()?
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Cannot get exe directory"))?
        .to_path_buf();
    
    let lib_path = find_noise_reduction_lib(&exe_dir)?;
    println!("Loading noise reduction library from: {:?}", lib_path);
    
    let api = init_noise_reducer(&lib_path)?;
    println!("Noise reduction library loaded successfully");
    
    let config = AudioConfig {
        sample_rate: 44100,
        channels: 1,
        buffer_size: 1024,
    };
    
    let mut audio_capture = AudioCapture::new(config);
    
    let reducer = NoiseReducer::new(api, 44100, 1024);
    audio_capture.set_noise_reducer(reducer);
    audio_capture.set_noise_reduction_enabled(true);
    audio_capture.set_noise_reduction_strength(0.8);
    
    println!("Starting IPC server on 127.0.0.1:9876");
    let server = IpcServer::new(audio_capture);
    
    server.run("127.0.0.1:9876").await?;
    
    Ok(())
}

fn find_noise_reduction_lib(exe_dir: &PathBuf) -> anyhow::Result<PathBuf> {
    let possible_paths = [
        exe_dir.join("noise_reduction.dll"),
        exe_dir.join("..").join("cpp").join("build").join("Release").join("noise_reduction.dll"),
        exe_dir.join("..").join("..").join("cpp").join("build").join("Release").join("noise_reduction.dll"),
        exe_dir.parent().unwrap_or(exe_dir).join("cpp").join("build").join("Release").join("noise_reduction.dll"),
    ];
    
    for path in &possible_paths {
        if path.exists() {
            return Ok(path.canonicalize()?);
        }
    }
    
    let current_dir = std::env::current_dir()?;
    let search_paths = [
        current_dir.join("cpp/build/Release"),
        current_dir.join("../cpp/build/Release"),
        current_dir.join("target/debug"),
        current_dir.join("target/release"),
    ];
    
    for dir in &search_paths {
        let dll_path = dir.join("noise_reduction.dll");
        if dll_path.exists() {
            return Ok(dll_path.canonicalize()?);
        }
    }
    
    Err(anyhow::anyhow!(
        "Cannot find noise_reduction.dll. Please build the C++ library first.\n\
        Search paths: {:?}",
        possible_paths
    ))
}
