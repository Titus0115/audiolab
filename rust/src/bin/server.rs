use audiolab::IpcServer;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    
    let server = IpcServer::new();
    server.run("127.0.0.1:9876").await?;
    
    Ok(())
}
