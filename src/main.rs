//! Unity MCP Server - Entry Point
//!
//! This is the main entry point for the Unity MCP server.

use clap::Parser;
use std::path::PathBuf;
use tracing::{error, info, Level};
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

use unity_mcp::server::McpServer;
use unity_mcp::transport::TransportMode;

/// Unity MCP Server - Model Context Protocol server for Unity Editor integration.
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Default Unity instance to target (project name, hash, or 'Name@hash').
    #[arg(long, env = "UNITY_MCP_DEFAULT_INSTANCE")]
    default_instance: Option<String>,

    /// Transport protocol to use: stdio or http.
    #[arg(long, default_value = "stdio", env = "UNITY_MCP_TRANSPORT")]
    transport: String,

    /// HTTP server URL (default: http://localhost:8080).
    #[arg(long, default_value = "http://localhost:8080", env = "UNITY_MCP_HTTP_URL")]
    http_url: String,

    /// HTTP server host (overrides URL host).
    #[arg(long, env = "UNITY_MCP_HTTP_HOST")]
    http_host: Option<String>,

    /// HTTP server port (overrides URL port).
    #[arg(long, env = "UNITY_MCP_HTTP_PORT")]
    http_port: Option<u16>,

    /// Optional per-launch token set by Unity for lifecycle management.
    #[arg(long, env = "UNITY_MCP_INSTANCE_TOKEN")]
    unity_instance_token: Option<String>,

    /// Optional path where the server will write its PID on startup.
    #[arg(long)]
    pidfile: Option<PathBuf>,

    /// Skip initial Unity connection attempt.
    #[arg(long, env = "UNITY_MCP_SKIP_STARTUP_CONNECT")]
    skip_startup_connect: bool,

    /// Log level (trace, debug, info, warn, error).
    #[arg(long, default_value = "info", env = "UNITY_MCP_LOG_LEVEL")]
    log_level: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    // Initialize logging
    init_logging(&args.log_level)?;

    info!("Unity MCP Server v{}", env!("CARGO_PKG_VERSION"));

    // Set environment variables from args
    if let Some(ref instance) = args.default_instance {
        std::env::set_var("UNITY_MCP_DEFAULT_INSTANCE", instance);
        info!("Using default Unity instance: {}", instance);
    }

    // Parse HTTP URL for host/port
    let url: url::Url = args.http_url.parse()?;
    let http_host = args
        .http_host
        .or_else(|| url.host_str().map(String::from))
        .unwrap_or_else(|| "localhost".to_string());
    let http_port = args.http_port.or(url.port()).unwrap_or(8080);

    std::env::set_var("UNITY_MCP_HTTP_HOST", &http_host);
    std::env::set_var("UNITY_MCP_HTTP_PORT", http_port.to_string());
    std::env::set_var("UNITY_MCP_TRANSPORT", &args.transport);

    // Write PID file if requested
    if let Some(ref pidfile) = args.pidfile {
        if let Some(parent) = pidfile.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(pidfile, std::process::id().to_string())?;
        info!("Wrote PID {} to {:?}", std::process::id(), pidfile);
    }

    // Set instance token if provided
    if let Some(ref token) = args.unity_instance_token {
        std::env::set_var("UNITY_MCP_INSTANCE_TOKEN", token);
    }

    // Create and run server
    let server = McpServer::new();

    let transport_mode = if args.transport.to_lowercase() == "http" {
        TransportMode::Http
    } else {
        TransportMode::Stdio
    };

    info!("Transport mode: {:?}", transport_mode);

    let result = match transport_mode {
        TransportMode::Http => {
            info!("Starting HTTP transport on {}:{}", http_host, http_port);
            server.run_http().await
        }
        TransportMode::Stdio => {
            info!("Starting STDIO transport");
            server.run_stdio().await
        }
    };

    if let Err(ref e) = result {
        error!("Server error: {}", e);
    }

    result.map_err(Into::into)
}

/// Initialize logging.
fn init_logging(level: &str) -> anyhow::Result<()> {
    let level = match level.to_lowercase().as_str() {
        "trace" => Level::TRACE,
        "debug" => Level::DEBUG,
        "info" => Level::INFO,
        "warn" => Level::WARN,
        "error" => Level::ERROR,
        _ => Level::INFO,
    };

    // Set up file logging
    let log_dir = unity_mcp::config::ServerConfig::log_dir();
    std::fs::create_dir_all(&log_dir)?;
    let log_file = log_dir.join("unity_mcp_server.log");

    let file_appender = tracing_appender::rolling::daily(&log_dir, "unity_mcp_server.log");
    let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);

    tracing_subscriber::registry()
        .with(
            EnvFilter::from_default_env()
                .add_directive(level.into())
                // Quiet noisy dependencies
                .add_directive("hyper=warn".parse()?)
                .add_directive("tower=warn".parse()?)
                .add_directive("tokio=warn".parse()?)
                .add_directive("reqwest=warn".parse()?),
        )
        .with(fmt::layer().with_writer(std::io::stderr))
        .with(fmt::layer().with_writer(non_blocking).with_ansi(false))
        .init();

    info!("Logging initialized at {} level", level);
    info!("Log file: {:?}", log_file);

    Ok(())
}
