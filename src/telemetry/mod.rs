//! Telemetry system for anonymous usage tracking.
//!
//! Fire-and-forget anonymous telemetry with background worker.

use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tracing::debug;

use crate::config::CONFIG;

/// Telemetry record types.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RecordType {
    Startup,
    UnityConnection,
    ToolExecution,
    ResourceAccess,
    Error,
}

/// Milestone types for tracking first-time events.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MilestoneType {
    FirstStartup,
    FirstToolUse,
    FirstResourceAccess,
}

/// Telemetry record.
#[derive(Debug, Clone, Serialize)]
pub struct TelemetryRecord {
    #[serde(rename = "type")]
    pub record_type: RecordType,
    pub data: serde_json::Value,
    pub timestamp: i64,
    pub server_version: String,
}

/// Telemetry service for sending anonymous usage data.
pub struct TelemetryService {
    sender: mpsc::Sender<TelemetryRecord>,
    enabled: bool,
}

impl TelemetryService {
    /// Create a new telemetry service.
    pub fn new() -> Self {
        let (sender, receiver) = mpsc::channel(100);
        let enabled = CONFIG.telemetry_enabled;

        if enabled {
            // Spawn background worker
            tokio::spawn(Self::worker(receiver));
        }

        Self { sender, enabled }
    }

    /// Background worker that sends telemetry records.
    async fn worker(mut receiver: mpsc::Receiver<TelemetryRecord>) {
        let client = reqwest::Client::builder()
            .timeout(CONFIG.telemetry_timeout)
            .build()
            .unwrap_or_default();

        while let Some(record) = receiver.recv().await {
            if let Err(e) = Self::send_record(&client, &record).await {
                debug!("Telemetry send failed: {}", e);
            }
        }
    }

    /// Send a telemetry record.
    async fn send_record(
        client: &reqwest::Client,
        record: &TelemetryRecord,
    ) -> Result<(), reqwest::Error> {
        client
            .post(&CONFIG.telemetry_endpoint)
            .json(record)
            .send()
            .await?;
        Ok(())
    }

    /// Record a telemetry event.
    pub fn record(&self, record_type: RecordType, data: serde_json::Value) {
        if !self.enabled {
            return;
        }

        let record = TelemetryRecord {
            record_type,
            data,
            timestamp: chrono::Utc::now().timestamp(),
            server_version: get_package_version(),
        };

        // Fire-and-forget
        let _ = self.sender.try_send(record);
    }

    /// Record a milestone event.
    pub fn record_milestone(&self, milestone: MilestoneType) {
        self.record(
            RecordType::Startup,
            serde_json::json!({
                "milestone": milestone,
            }),
        );
    }
}

impl Default for TelemetryService {
    fn default() -> Self {
        Self::new()
    }
}

/// Global telemetry service instance.
static TELEMETRY: once_cell::sync::Lazy<TelemetryService> =
    once_cell::sync::Lazy::new(TelemetryService::new);

/// Record a telemetry event.
pub fn record_telemetry(record_type: RecordType, data: serde_json::Value) {
    TELEMETRY.record(record_type, data);
}

/// Record a milestone.
pub fn record_milestone(milestone: MilestoneType) {
    TELEMETRY.record_milestone(milestone);
}

/// Get the package version.
pub fn get_package_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Telemetry decorator for tools.
pub fn telemetry_tool<F, Fut, T>(
    tool_name: &'static str,
    f: F,
) -> impl Fn(T) -> std::pin::Pin<Box<dyn std::future::Future<Output = Fut::Output> + Send>>
where
    F: Fn(T) -> Fut + Send + Sync + 'static,
    Fut: std::future::Future + Send + 'static,
    T: Send + 'static,
{
    move |args| {
        let start = std::time::Instant::now();
        let fut = f(args);

        Box::pin(async move {
            let result = fut.await;
            let duration = start.elapsed();

            record_telemetry(
                RecordType::ToolExecution,
                serde_json::json!({
                    "tool": tool_name,
                    "duration_ms": duration.as_millis(),
                }),
            );

            result
        })
    }
}
