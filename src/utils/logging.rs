//! Configuración de logging

use std::path::PathBuf;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter, Layer};

/// Inicializar logging con archivo rotativo y consola
pub fn init_logging(log_dir: Option<PathBuf>, log_level: &str) -> WorkerGuard {
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(log_level));

    let console_layer = fmt::layer()
        .with_target(false)
        .with_thread_ids(true)
        .with_file(true)
        .with_line_number(true)
        .with_ansi(cfg!(not(target_os = "windows")))
        .with_filter(env_filter.clone());

    let (file_layer, guard) = if let Some(dir) = log_dir {
        std::fs::create_dir_all(&dir).ok();
        let file_appender = tracing_appender::rolling::daily(dir, "rustytranslate.log");
        let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

        let file_layer = fmt::layer()
            .with_writer(non_blocking)
            .with_ansi(false)
            .with_target(true)
            .with_thread_ids(true)
            .with_file(true)
            .with_line_number(true)
            .json()
            .with_filter(env_filter);

        (Some(file_layer), Some(guard))
    } else {
        (None, None)
    };

    let subscriber = tracing_subscriber::registry().with(console_layer);

    if let Some(file_layer) = file_layer {
        subscriber.with(file_layer).init();
    } else {
        subscriber.init();
    }

    guard.expect("Failed to create log guard")
}

/// Inicializar logging simple (solo consola)
pub fn init_simple_logging(log_level: &str) {
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(log_level));

    fmt::fmt()
        .with_env_filter(env_filter)
        .with_target(false)
        .with_thread_ids(true)
        .with_file(true)
        .with_line_number(true)
        .with_ansi(cfg!(not(target_os = "windows")))
        .init();
}

/// Obtener directorio de logs
pub fn get_log_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("com", "rustytranslate", "RustyTranslate")
        .map(|dirs| dirs.cache_dir().join("logs"))
}

#[cfg(test)]
pub fn init_test_logging() {
    let _ = fmt::fmt()
        .with_env_filter("debug")
        .with_test_writer()
        .try_init();
}