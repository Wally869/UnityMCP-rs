//! Unity MCP Server - Rust Implementation
//!
//! This crate provides an MCP (Model Context Protocol) server for interacting
//! with the Unity Game Engine Editor. It supports both HTTP/WebSocket and STDIO
//! transport modes.

pub mod config;
pub mod error;
pub mod mcp_handler;
pub mod middleware;
pub mod models;
pub mod server;
pub mod services;
pub mod telemetry;
pub mod transport;
pub mod utils;

pub use config::ServerConfig;
pub use error::{Error, Result};
pub use server::McpServer;
