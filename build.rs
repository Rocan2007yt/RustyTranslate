//! Build script para descargar modelos necesarios al compilar
//!
//! Variables de entorno:
//! - SKIP_MODEL_DOWNLOAD=1: Saltar descarga de modelos (útil en CI)
//! - CI=1: Igual que SKIP_MODEL_DOWNLOAD (detecta CI automáticamente)
//! - MODELS_DIR: Directorio personalizado para modelos (por defecto: assets/models)
//! - ARGOS_MIRROR: Mirror para modelos argos (argos-net, github, argosopentech)

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const MODELS_DIR: &str = "assets/models";

const ARGOS_MODELS: &[(&str, &str, &str)] = &[
    ("es", "en", "translate-es_en-1_1.argosmodel"),
    ("en", "es", "translate-en_es-1_1.argosmodel"),
    ("es", "fr", "translate-es_fr-1_1.argosmodel"),
    ("fr", "es", "translate-fr_es-1_1.argosmodel"),
    ("es", "de", "translate-es_de-1_1.argosmodel"),
    ("de", "es", "translate-de_es-1_1.argosmodel"),
    ("es", "it", "translate-es_it-1_1.argosmodel"),
    ("it", "es", "translate-it_es-1_1.argosmodel"),
    ("es", "pt", "translate-es_pt-1_1.argosmodel"),
    ("pt", "es", "translate-pt_es-1_1.argosmodel"),
    ("en", "fr", "translate-en_fr-1_1.argosmodel"),
    ("fr", "en", "translate-fr_en-1_1.argosmodel"),
    ("en", "de", "translate-en_de-1_1.argosmodel"),
    ("de", "en", "translate-de_en-1_1.argosmodel"),
    ("en", "zh", "translate-en_zh-1_1.argosmodel"),
    ("zh", "en", "translate-zh_en-1_1.argosmodel"),
];

// URLs de descarga para modelos argos-translate
// argos-net.com/v1/ es el mirror que funciona actualmente (argosopentech.com/argospm/ está caído)
// Nota: las versiones en argos-net.com son más nuevas (1.9, 1.9.6, etc.) que las 1.1 que esperamos
// Los nombres de archivo en el código se mantienen por compatibilidad; si falla la descarga,
// los modelos se obtendrán en runtime vía argos-translate Python package
const ARGOS_PRIMARY_BASE: &str = "https://argos-net.com/v1/";
const ARGOS_FALLBACK_BASE: &str =
    "https://github.com/argosopentech/argos-translate/releases/download/v1.1.0/";
const ARGOS_LEGACY_BASE: &str = "https://www.argosopentech.com/argospm/";

// Modelos OCR PP-OCRv4 (sherpa-onnx)
// Fuente: Hugging Face webnn/PP-OCRv4-ONNX (archivos tienen prefijo ch_)
// Los renombramos tras descargar para coincidir con lo que espera el código (ppocr_v4_*)
const OCR_MODELS: &[(&str, &str, &str)] = &[
    (
        "ppocr_v4_det.onnx",
        "ch_PP-OCRv4_det.onnx",
        "https://huggingface.co/webnn/PP-OCRv4-ONNX/resolve/main/ch_PP-OCRv4_det.onnx",
    ),
    (
        "ppocr_v4_rec.onnx",
        "ch_PP-OCRv4_rec.onnx",
        "https://huggingface.co/webnn/PP-OCRv4-ONNX/resolve/main/ch_PP-OCRv4_rec.onnx",
    ),
    (
        "ppocr_keys_v1.txt",
        "ch_PP-OCR_keys_v1.txt",
        "https://huggingface.co/webnn/PP-OCRv4-ONNX/resolve/main/ch_PP-OCR_keys_v1.txt",
    ),
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/");
    println!("cargo:rerun-if-env-changed=SKIP_MODEL_DOWNLOAD");
    println!("cargo:rerun-if-env-changed=CI");
    println!("cargo:rerun-if-env-changed=MODELS_DIR");
    println!("cargo:rerun-if-env-changed=ARGOS_MIRROR");

    // Windows: icono del ejecutable (.exe) desde el logo pack
    #[cfg(windows)]
    if env::var("TARGET")
        .map(|t| t.contains("windows"))
        .unwrap_or(false)
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icons/rustytranslate.ico");
        res.set("ProductName", "RustyTranslate");
        res.set(
            "FileDescription",
            "RustyTranslate - Traductor offline con OCR",
        );
        res.set("LegalCopyright", "Copyright (c) 2026 Rocan2007yt");
        if let Err(e) = res.compile() {
            println!("cargo:warning=winresource: {e}");
        }
    }

    let out_dir = env::var("OUT_DIR").unwrap();
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();

    // Permitir directorio de modelos configurable via env var (útil para CI caching)
    let models_base = env::var("MODELS_DIR").unwrap_or_else(|_| MODELS_DIR.to_string());
    let models_dir = Path::new(&manifest_dir).join(&models_base);
    let translation_dir = models_dir.join("translation");
    let ocr_dir = models_dir.join("ocr");

    fs::create_dir_all(&translation_dir).expect("Failed to create translation models dir");
    fs::create_dir_all(&ocr_dir).expect("Failed to create OCR models dir");

    let skip_download = should_download_models();

    if skip_download {
        println!(
            "cargo:warning=Descarga de modelos habilitada - verificando modelos existentes..."
        );
        download_translation_models(&translation_dir);
        download_ocr_models(&ocr_dir);
    } else {
        println!(
            "cargo:warning=Saltando descarga de modelos (SKIP_MODEL_DOWNLOAD=1 o CI detectado)"
        );
        println!("cargo:warning=Los modelos se descargarán en runtime si faltan, o inclúyelos en releases");
    }

    // Siempre copiar al OUT_DIR y generar model_paths.rs, aunque no existan modelos
    // Esto permite que el build pase en CI sin modelos locales
    copy_models_to_out_dir(&translation_dir, &ocr_dir, &PathBuf::from(&out_dir));
    generate_model_paths(&translation_dir, &ocr_dir);
}

fn should_download_models() -> bool {
    // No descargar en CI o si se fuerza SKIP_MODEL_DOWNLOAD
    if env::var("CI").is_ok() || env::var("SKIP_MODEL_DOWNLOAD").is_ok() {
        return false;
    }

    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let models_base = env::var("MODELS_DIR").unwrap_or_else(|_| MODELS_DIR.to_string());
    let translation_dir = Path::new(&manifest_dir)
        .join(&models_base)
        .join("translation");
    let ocr_dir = Path::new(&manifest_dir).join(&models_base).join("ocr");

    // Descargar si no existen directorios o están vacíos
    !translation_dir.exists()
        || !ocr_dir.exists()
        || fs::read_dir(&translation_dir)
            .map(|mut d| d.next().is_none())
            .unwrap_or(true)
        || fs::read_dir(&ocr_dir)
            .map(|mut d| d.next().is_none())
            .unwrap_or(true)
}

fn download_translation_models(dir: &Path) {
    println!("cargo:warning=Descargando modelos de traducción argos-translate...");

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .expect("Failed to create HTTP client");

    // Determinar mirror a usar via env var ARGOS_MIRROR
    // Opciones: "argos-net" (default, funcional), "github", "argosopentech" (legacy, caído)
    let mirror = env::var("ARGOS_MIRROR").unwrap_or_else(|_| "argos-net".to_string());
    let (primary_base, fallback1_base, fallback2_base) = match mirror.as_str() {
        "github" => (ARGOS_FALLBACK_BASE, ARGOS_PRIMARY_BASE, ARGOS_LEGACY_BASE),
        "argosopentech" => (ARGOS_LEGACY_BASE, ARGOS_PRIMARY_BASE, ARGOS_FALLBACK_BASE),
        _ => (ARGOS_PRIMARY_BASE, ARGOS_FALLBACK_BASE, ARGOS_LEGACY_BASE), // default: argos-net first
    };

    for (_from, _to, filename) in ARGOS_MODELS {
        let dest = dir.join(filename);
        if dest.exists() {
            println!("cargo:warning=Modelo {} ya existe, saltando", filename);
            continue;
        }

        // Intentar primary, luego fallbacks
        let urls = [
            format!("{}{}", primary_base, filename),
            format!("{}{}", fallback1_base, filename),
            format!("{}{}", fallback2_base, filename),
        ];
        let sources = ["primary", "fallback1", "fallback2"];
        let mut downloaded = false;

        for (idx, url) in urls.iter().enumerate() {
            let source = sources[idx];
            println!(
                "cargo:warning=Descargando {} desde {} ({})",
                filename, url, source
            );

            match download_file_with_backoff(&client, url, &dest) {
                Ok(_) => {
                    println!("cargo:warning=✓ {} (via {})", filename, source);
                    downloaded = true;
                    break;
                }
                Err(e) => {
                    println!("cargo:warning=✗ Error en {} ({}) - {}", filename, source, e);
                    if idx < urls.len() - 1 {
                        println!("cargo:warning=  → Intentando mirror alternativo...");
                    }
                }
            }
        }

        if !downloaded {
            println!(
                "cargo:warning=⚠ Modelo {} NO descargado - se intentará en runtime via argos-translate",
                filename
            );
        }
    }
}

fn download_ocr_models(dir: &Path) {
    println!("cargo:warning=Descargando modelos OCR sherpa-onnx PP-OCRv4...");

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .expect("Failed to create HTTP client");

    for (dest_filename, src_filename, url) in OCR_MODELS {
        let dest = dir.join(dest_filename);
        if dest.exists() {
            println!(
                "cargo:warning=Modelo OCR {} ya existe, saltando",
                dest_filename
            );
            continue;
        }

        // Descargar a archivo temporal con nombre original de HF, luego renombrar
        let temp_dest = dir.join(src_filename);
        println!(
            "cargo:warning=Descargando {} (como {}) desde {}",
            dest_filename, src_filename, url
        );

        match download_file_with_backoff(&client, url, &temp_dest) {
            Ok(_) => {
                // Renombrar al nombre esperado por el código
                if let Err(e) = fs::rename(&temp_dest, &dest) {
                    println!("cargo:warning=✗ Error renombrando {}: {}", dest_filename, e);
                    // Intentar copiar y borrar temporal
                    if fs::copy(&temp_dest, &dest).is_ok() {
                        let _ = fs::remove_file(&temp_dest);
                        println!("cargo:warning=✓ {} (copiado)", dest_filename);
                    } else {
                        println!("cargo:warning=⚠ Modelo OCR {} NO disponible", dest_filename);
                    }
                } else {
                    println!("cargo:warning=✓ {}", dest_filename);
                }
            }
            Err(e) => {
                println!("cargo:warning=✗ Error descargando {}: {}", dest_filename, e);
                println!(
                    "cargo:warning=⚠ Modelo OCR {} NO descargado - se intentará en runtime",
                    dest_filename
                );
                // Limpiar archivo temporal si existe
                let _ = fs::remove_file(&temp_dest);
            }
        }
    }
}

/// Descarga con reintentos y backoff exponencial
fn download_file_with_backoff(
    client: &reqwest::blocking::Client,
    url: &str,
    dest: &Path,
) -> anyhow::Result<()> {
    const MAX_RETRIES: u32 = 3;
    const BASE_DELAY_SECS: u64 = 2;

    for attempt in 1..=MAX_RETRIES {
        match client.get(url).send() {
            Ok(mut resp) => {
                if resp.status().is_success() {
                    let mut file = fs::File::create(dest)?;
                    resp.copy_to(&mut file)?;
                    return Ok(());
                } else {
                    let status = resp.status();
                    eprintln!("HTTP {}: {}", status, url);
                    // No reintentar en errores 4xx (client errors)
                    if status.is_client_error() {
                        anyhow::bail!("Error HTTP {}: {}", status, url);
                    }
                }
            }
            Err(e) => {
                eprintln!("Intento {}/{} fallido: {}", attempt, MAX_RETRIES, e);
            }
        }

        if attempt < MAX_RETRIES {
            let delay = BASE_DELAY_SECS * 2_u64.pow(attempt - 1); // 2s, 4s, 8s...
            println!("cargo:warning=  Reintentando en {}s...", delay);
            std::thread::sleep(std::time::Duration::from_secs(delay));
        }
    }

    anyhow::bail!(
        "Falló descarga después de {} intentos: {}",
        MAX_RETRIES,
        url
    )
}

fn copy_models_to_out_dir(translation_dir: &Path, ocr_dir: &Path, out_dir: &Path) {
    let out_models = out_dir.join("models");
    let out_translation = out_models.join("translation");
    let out_ocr = out_models.join("ocr");

    fs::create_dir_all(&out_translation).ok();
    fs::create_dir_all(&out_ocr).ok();

    // Copiar modelos de traducción si existen
    if let Ok(entries) = fs::read_dir(translation_dir) {
        for entry in entries.flatten() {
            let dest = out_translation.join(entry.file_name());
            fs::copy(entry.path(), &dest).ok();
        }
    }

    // Copiar modelos OCR si existen
    if let Ok(entries) = fs::read_dir(ocr_dir) {
        for entry in entries.flatten() {
            let dest = out_ocr.join(entry.file_name());
            fs::copy(entry.path(), &dest).ok();
        }
    }

    // Exportar rutas para uso en runtime (incluso si directorios están vacíos)
    println!(
        "cargo:rustc-env=TRANSLATION_MODELS_DIR={}",
        out_translation.display()
    );
    println!("cargo:rustc-env=OCR_MODELS_DIR={}", out_ocr.display());
}

fn generate_model_paths(translation_dir: &Path, ocr_dir: &Path) {
    // Escribir en OUT_DIR: nunca en src/ (evita rutas absolutas commiteadas)
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    fs::create_dir_all(&out_dir).ok();

    let mut content = String::from(
        "// Rutas de modelos generadas automáticamente por build.rs\n// NO EDITAR MANUALMENTE\n\n",
    );

    // Rutas base (pueden no existir en CI, pero ModelManager las usará en runtime)
    content.push_str(&format!(
        "pub const TRANSLATION_MODELS_DIR: &str = \"{}\";\n",
        translation_dir.display().to_string().replace('\\', "\\\\")
    ));

    content.push_str(&format!(
        "pub const OCR_MODELS_DIR: &str = \"{}\";\n",
        ocr_dir.display().to_string().replace('\\', "\\\\")
    ));

    content.push_str(
        "\n/// Modelos de traducción disponibles (metadatos, no requieren archivo presente)\n",
    );
    content.push_str("pub const AVAILABLE_TRANSLATION_MODELS: &[(&str, &str, &str)] = &[\n");
    for (from, to, filename) in ARGOS_MODELS {
        content.push_str(&format!(
            "    (\"{}\", \"{}\", \"{}\"),\n",
            from, to, filename
        ));
    }
    content.push_str("];\n");

    content.push_str("\n/// Modelos OCR disponibles (metadatos)\n");
    content.push_str("pub const AVAILABLE_OCR_MODELS: &[(&str, &str, &str)] = &[\n");
    for (dest_filename, src_filename, _) in OCR_MODELS {
        content.push_str(&format!(
            "    (\"{}\", \"{}\", \"\"),\n",
            dest_filename, src_filename
        ));
    }
    content.push_str("];\n");

    // Helper para verificar si modelos están disponibles en runtime
    content.push_str("\n/// Verifica si hay al menos un modelo de traducción instalado\n");
    content.push_str("pub fn has_translation_models() -> bool {\n");
    content.push_str("    std::path::Path::new(TRANSLATION_MODELS_DIR).read_dir()\n");
    content.push_str("        .map(|mut d| d.any(|e| e.is_ok_and(|e| e.path().extension().is_some_and(|ext| ext == \"argosmodel\"))))\n");
    content.push_str("        .unwrap_or(false)\n");
    content.push_str("}\n");

    content.push_str("\n/// Verifica si modelos OCR esenciales están instalados\n");
    content.push_str("pub fn has_ocr_models() -> bool {\n");
    content.push_str("    let dir = std::path::Path::new(OCR_MODELS_DIR);\n");
    content.push_str("    let has_det = dir.join(\"ppocr_v4_det.onnx\").exists();\n");
    content.push_str("    let has_rec = dir.join(\"ppocr_v4_rec.onnx\").exists();\n");
    content.push_str("    let has_keys = dir.join(\"ppocr_keys_v1.txt\").exists();\n");
    content.push_str("    has_det && has_rec && has_keys\n");
    content.push_str("}\n");

    let generated_path = out_dir.join("model_paths.rs");
    fs::write(&generated_path, content).expect("Failed to write generated model paths");
    println!("cargo:warning=Generado {}", generated_path.display());
}
