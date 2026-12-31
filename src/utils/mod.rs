//! Utilidades varias

pub mod image;
pub mod logging;
#[cfg(feature = "global-hotkeys")]
pub mod shortcuts;

use std::path::PathBuf;

/// Obtener directorio de assets
pub fn assets_dir() -> PathBuf {
    if let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") {
        PathBuf::from(manifest_dir).join("assets")
    } else {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.join("assets")))
            .unwrap_or_else(|| PathBuf::from("assets"))
    }
}

/// Formatear duración en texto legible
pub fn format_duration(duration: std::time::Duration) -> String {
    let secs = duration.as_secs();
    if secs < 60 {
        format!("{}s", secs)
    } else if secs < 3600 {
        format!("{}m {}s", secs / 60, secs % 60)
    } else {
        format!("{}h {}m", secs / 3600, (secs % 3600) / 60)
    }
}

/// Formatear bytes en texto legible
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit_idx = 0;

    while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
        size /= 1024.0;
        unit_idx += 1;
    }

    if unit_idx == 0 {
        format!("{} {}", bytes, UNITS[unit_idx])
    } else {
        format!("{:.1} {}", size, UNITS[unit_idx])
    }
}

/// Truncate by Unicode scalar values, never byte offsets.
pub fn truncate(text: &str, max_len: usize) -> String {
    if text.chars().count() <= max_len {
        return text.to_owned();
    }
    if max_len <= 3 {
        return text.chars().take(max_len).collect();
    }
    format!("{}...", text.chars().take(max_len - 3).collect::<String>())
}

/// Atomic replacement using a new private sibling file; preserve old data on error.
pub fn atomic_write(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    std::fs::create_dir_all(parent)?;
    let temp = parent.join(format!(".rustytranslate-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> std::io::Result<()> {
        let mut options = std::fs::OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp)?;
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(temp);
    }
    result
}

/// Generar ID único corto
pub fn short_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("{:x}", nanos)[..8].to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn unicode_truncate_never_panics() {
        assert_eq!(super::truncate("áéíóú🌍", 5), "áé...");
    }
    #[test]
    fn atomic_replace() {
        let dir =
            std::env::temp_dir().join(format!("rustytranslate-test-{}", uuid::Uuid::new_v4()));
        let path = dir.join("settings.json");
        super::atomic_write(&path, b"old").unwrap();
        super::atomic_write(&path, b"new").unwrap();
        assert_eq!(std::fs::read(path).unwrap(), b"new");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
