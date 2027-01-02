//! RustyTranslate - Traductor nativo offline con OCR (punto de entrada)
//
// La crate se compila como binario de escritorio (src/main.rs) y como
// cdylib para Android (android_main, usado por GameActivity vía Gradle).

#[cfg(target_os = "android")]
mod android_bridge;
pub mod app;
pub mod generated;
pub mod lang;
pub mod ocr;
#[cfg(any(feature = "sherpa-ocr", feature = "opus-onnx"))]
mod onnx_runtime;
#[cfg(not(target_os = "android"))]
mod self_test;
pub mod settings;
pub mod translation;
pub mod ui;
pub mod utils;

use tracing_subscriber::{fmt, EnvFilter};

/// Icono embebido: ventana/taskbar igual en todas las plataformas.
/// (Antes se leía assets/icons/app.png por ruta relativa y no existía.)
static ICON_PNG: &[u8] = include_bytes!("../assets/icons/icon.png");

pub fn run_desktop() {
    #[cfg(not(target_os = "android"))]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--self-test")) {
        let require_translation = std::env::args_os()
            .skip(2)
            .any(|arg| arg == "--require-translation");
        if let Err(e) = self_test::run(require_translation) {
            eprintln!("RustyTranslate self-test: {e:#}");
            std::process::exit(1);
        }
        return;
    }
    init_logging();

    std::panic::set_hook(Box::new(|panic_info| {
        tracing::error!("Panic: {}", panic_info);
        if let Some(location) = panic_info.location() {
            tracing::error!("En {}:{}", location.file(), location.line());
        }
    }));

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1200.0, 800.0])
        .with_min_inner_size([800.0, 600.0])
        .with_title("RustyTranslate - Traductor offline con OCR");

    if let Some(icon) = load_icon() {
        viewport = viewport.with_icon(icon);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        centered: true,
        renderer: eframe::Renderer::Wgpu,
        multisampling: 4,
        depth_buffer: 0,
        stencil_buffer: 0,
        hardware_acceleration: eframe::HardwareAcceleration::Preferred,
        persist_window: true,
        ..Default::default()
    };

    if let Err(e) = eframe::run_native(
        "RustyTranslate",
        native_options,
        Box::new(|cc| Ok(Box::new(app::TraductorApp::new(cc)))),
    ) {
        tracing::error!("Error ejecutando aplicación: {}", e);
        std::process::exit(1);
    }
}

/// Punto de entrada Android (GameActivity carga librustytranslate.so y
/// busca el símbolo `android_main`). Ver android/app/build.gradle.
#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(app: android_activity::AndroidApp) {
    if let Some(path) = app.internal_data_path() {
        std::env::set_var("RUSTYTRANSLATE_DATA_DIR", path);
    }
    init_logging();
    android_bridge::setup(app.clone());

    use winit::platform::android::EventLoopBuilderExtAndroid;

    let mut native_options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    native_options.event_loop_builder = Some(Box::new(move |builder| {
        builder.with_android_app(app);
    }));

    if let Err(e) = eframe::run_native(
        "RustyTranslate",
        native_options,
        Box::new(|cc| Ok(Box::new(app::TraductorApp::new(cc)))),
    ) {
        tracing::error!("Error ejecutando aplicación: {}", e);
    }
    android_bridge::clear();
}

fn init_logging() {
    // Release Windows builds have no console. Keep useful diagnostics in a
    // local rolling log, but suppress per-frame graphics messages by default.
    const WINDOWS_RELEASE_FILTER: &str =
        "info,rustytranslate=info,eframe=warn,egui=warn,wgpu=warn,wgpu_core=warn,wgpu_hal=warn,naga=warn";
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(if cfg!(all(target_os = "windows", not(debug_assertions))) {
            WINDOWS_RELEASE_FILTER
        } else {
            "info,rustytranslate=debug,eframe=warn,egui=warn"
        })
    });

    let subscriber = fmt()
        .with_env_filter(filter)
        .with_target(false)
        .with_thread_ids(true)
        .with_file(true)
        .with_line_number(true)
        .with_ansi(cfg!(not(target_os = "windows")));

    #[cfg(all(target_os = "windows", not(debug_assertions)))]
    {
        use tracing_appender::rolling::{RollingFileAppender, Rotation};

        let appender = settings::AppSettings::cache_dir().ok().and_then(|dir| {
            RollingFileAppender::builder()
                .rotation(Rotation::DAILY)
                .filename_prefix("rustytranslate")
                .filename_suffix("log")
                .max_log_files(7)
                .build(dir.join("logs"))
                .ok()
        });
        if let Some(appender) = appender {
            // Synchronous writes keep startup/panic diagnostics even if the
            // process exits immediately. Failure to create logs must not
            // prevent the graphical application from starting.
            let _ = subscriber.with_writer(appender).try_init();
        } else {
            let _ = subscriber.try_init();
        }
    }

    #[cfg(not(all(target_os = "windows", not(debug_assertions))))]
    let _ = subscriber.try_init();

    tracing::info!(
        "=== Iniciando RustyTranslate v{} ===",
        env!("CARGO_PKG_VERSION")
    );
    tracing::info!(
        "OS: {}, Arch: {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
}

fn load_icon() -> Option<std::sync::Arc<egui::IconData>> {
    let img = image::load_from_memory(ICON_PNG).ok()?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(std::sync::Arc::new(egui::IconData {
        rgba: rgba.into_raw(),
        width,
        height,
    }))
}
