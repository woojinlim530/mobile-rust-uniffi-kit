use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// Callback implemented natively by Swift (`OSLog`) and Kotlin (`android.util.Log`).
#[uniffi::export(callback_interface)]
pub trait LogSink: Send + Sync {
    fn log(&self, level: LogLevel, target: String, message: String);
}

pub(crate) fn emit_log(
    sink: Option<&Arc<dyn LogSink>>,
    level: LogLevel,
    target: &str,
    message: &str,
) {
    if let Some(s) = sink {
        s.log(level, target.to_string(), message.to_string());
    }
}
