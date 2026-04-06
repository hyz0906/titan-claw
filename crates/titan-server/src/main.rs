//! Titan-Server: HTTP Server entry point.

use std::env;
use std::net::SocketAddr;
use std::sync::Arc;
use titan_llm::{OpenAiClient, OpenAiClientConfig};
use titan_server::{create_router, ServerState};
use titan_session::InMemorySessionManager;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            env::var("RUST_LOG").unwrap_or_else(|_| "titan_server=debug,tower_http=debug".into()),
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();

    // Get configuration from environment
    let host = env::var("TITAN_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
    let port = env::var("TITAN_PORT")
        .unwrap_or_else(|_| "3000".to_string())
        .parse::<u16>()?;
    let addr: SocketAddr = format!("{}:{}", host, port).parse()?;

    // Get LLM configuration
    let api_key = env::var("OPENAI_API_KEY")
        .expect("OPENAI_API_KEY must be set");
    let model = env::var("OPENAI_MODEL")
        .unwrap_or_else(|_| "gpt-4".to_string());
    let base_url = env::var("OPENAI_BASE_URL").ok();

    // Create LLM client
    let config = if let Some(url) = base_url {
        OpenAiClientConfig::new(url, api_key, model)
    } else {
        OpenAiClientConfig::openai(api_key, model)
    };
    let llm_client = Arc::new(OpenAiClient::new(config));

    // Create session manager
    let session_manager = Arc::new(InMemorySessionManager::new());

    // Create server state
    let state = ServerState {
        session_manager,
        llm_client,
        _phantom: std::marker::PhantomData,
    };

    // Create router
    let app = create_router(state);

    // Add CORS layer
    let app = app.layer(
        tower_http::cors::CorsLayer::new()
            .allow_origin(tower_http::cors::Any)
            .allow_methods(tower_http::cors::Any)
            .allow_headers(tower_http::cors::Any),
    );

    tracing::info!("🚀 Titan-Server starting on {}", addr);

    // Start server
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
