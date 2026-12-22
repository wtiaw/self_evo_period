mod api;
mod broker;
mod card_gen;
mod cards;
mod config;
mod engine;
mod feeds;
mod indicators;
mod llm;
mod manager;
mod net;
mod risk;

use std::net::SocketAddr;

use axum::Router;
use manager::AppState;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--gen-cards") {
        let count = args
            .windows(2)
            .find(|w| w[0] == "--count")
            .and_then(|w| w[1].parse::<usize>().ok())
            .unwrap_or(35);
        if let Err(error) = card_gen::run_cli(count).await {
            eprintln!("card generator error: {error}");
            std::process::exit(1);
        }
        return;
    }
    if let Err(error) = run().await {
        eprintln!("server error: {error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let state = AppState::load().await?;
    let settings = state.settings().await;
    let host = settings.bind_host.clone();
    let port = settings.bind_port;
    config::validate_bind_host(&host)?;
    let address: SocketAddr = format!("{host}:{port}").parse()?;
    let app: Router = api::router(state);
    println!("trader backend listening on http://{address}");
    let listener = tokio::net::TcpListener::bind(address).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
