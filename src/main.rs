//! RustyTranslate - Ejecutable de escritorio (la lógica vive en lib.rs)

// Windows release builds open only the graphical app, not an extra console.
// Keep the console in developer/debug builds and leave other targets unchanged.
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    rustytranslate::run_desktop();
}
