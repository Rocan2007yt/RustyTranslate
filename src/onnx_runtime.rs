//! Single local ONNX Runtime environment. No downloads or telemetry on inference.
use anyhow::{anyhow, Result};
use ort::{
    environment::Environment,
    session::{
        builder::{GraphOptimizationLevel, SessionBuilder},
        Session,
    },
};
use std::{path::PathBuf, sync::OnceLock};

fn library_candidates() -> Vec<PathBuf> {
    let name = format!(
        "{}onnxruntime{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_SUFFIX
    );
    let mut paths = Vec::new();
    if let Some(path) = std::env::var_os("ORT_DYLIB_PATH") {
        paths.push(path.into());
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(dir.join(&name));
            paths.push(dir.join("../lib").join(&name));
            paths.push(dir.join("../lib/rustytranslate").join(&name));
            paths.push(dir.join("../Frameworks").join(&name));
        }
    }
    // Android's dynamic linker looks in the APK's application private native library directory.
    #[cfg(target_os = "android")]
    paths.push(name.into());
    paths
}

pub fn environment() -> Result<&'static Environment> {
    static ENV: OnceLock<Result<Environment, String>> = OnceLock::new();
    ENV.get_or_init(|| {
        let mut errors = Vec::new();
        for path in library_candidates() {
            #[cfg(not(target_os = "android"))]
            if !path.is_file() { continue; }
            match ort::init_from(&path) {
                Ok(builder) => return builder.with_telemetry(false).build().map_err(|e| e.to_string()),
                Err(e) => errors.push(format!("{}: {e}", path.display())),
            }
        }
        Err(format!("ONNX Runtime no disponible. Reinstala RustyTranslate o instala el runtime compatible. {}", errors.join("; ")))
    }).as_ref().map_err(|e| anyhow!("{e}"))
}

pub fn builder(threads: usize) -> Result<SessionBuilder> {
    Session::builder(environment()?)
        .map_err(|e| anyhow!("{e}"))?
        .with_intra_threads(threads.clamp(1, 16))
        .map_err(|e| anyhow!("{e}"))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| anyhow!("{e}"))
}
