//! Build script para descargar modelos necesarios al compilar

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const MODELS_DIR: &str = "assets/models";
const TRANSLATION_MODELS_DIR: &str = "assets/models/translation";
const OCR_MODELS_DIR: &str = "assets/models/ocr";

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

const ARGOS_BASE_URL: &str = "https://www.argosopentech.com/argospm/";

const OCR_MODELS: &[(&str, &str)] = &[
    ("ppocr_v4_det.onnx", "https://github.com/k2-fsa/sherpa-onnx/releases/download/ocr-models/ppocr_v4_det.onnx"),
    ("ppocr_v4_rec.onnx", "https://github.com/k2-fsa/sherpa-onnx/releases/download/ocr-models/ppocr_v4_rec.onnx"),
    ("ppocr_keys_v1.txt", "https://github.com/k2-fsa/sherpa-onnx/releases/download/ocr-models/ppocr_keys_v1.txt"),
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/");

    // Windows: icono del ejecutable (.exe) desde el logo pack
    #[cfg(windows)]
    if env::var("TARGET").map(|t| t.contains("windows")).unwrap_or(false) {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icons/rustytranslate.ico");
        res.set("ProductName", "RustyTranslate");
        res.set("FileDescription", "RustyTranslate - Traductor offline con OCR");
        res.set("LegalCopyright", "Copyright (c) 2026 Rocan2007yt");
        if let Err(e) = res.compile() {
            println!("cargo:warning=winresource: {e}");
        }
    }

    let out_dir = env::var("OUT_DIR").unwrap();
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let models_dir = Path::new(&manifest_dir).join(MODELS_DIR);
    let translation_dir = models_dir.join("translation");
    let ocr_dir = models_dir.join("ocr");

    fs::create_dir_all(&translation_dir).expect("Failed to create translation models dir");
    fs::create_dir_all(&ocr_dir).expect("Failed to create OCR models dir");

    if should_download_models() {
        download_translation_models(&translation_dir);
        download_ocr_models(&ocr_dir);
    }

    copy_models_to_out_dir(&translation_dir, &ocr_dir, &PathBuf::from(&out_dir));
    generate_model_paths(&translation_dir, &ocr_dir);
}

fn should_download_models() -> bool {
    // No descargar en CI - los modelos se descargan en runtime o se incluyen en releases
    if env::var("CI").is_ok() || env::var("SKIP_MODEL_DOWNLOAD").is_ok() {
        return false;
    }

    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let translation_dir = Path::new(&manifest_dir).join(TRANSLATION_MODELS_DIR);
    let ocr_dir = Path::new(&manifest_dir).join(OCR_MODELS_DIR);

    !translation_dir.exists() || !ocr_dir.exists() ||
    fs::read_dir(&translation_dir).map(|mut d| d.next().is_none()).unwrap_or(true) ||
    fs::read_dir(&ocr_dir).map(|mut d| d.next().is_none()).unwrap_or(true)
}

fn download_translation_models(dir: &Path) {
    println!("cargo:warning=Descargando modelos de traducción argos-translate...");

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .expect("Failed to create HTTP client");

    for (_from, _to, filename) in ARGOS_MODELS {
        let dest = dir.join(filename);
        if dest.exists() {
            println!("cargo:warning=Modelo {} ya existe, saltando", filename);
            continue;
        }

        let url = format!("{}{}", ARGOS_BASE_URL, filename);
        println!("cargo:warning=Descargando {} desde {}", filename, url);

        match download_file(&client, &url, &dest) {
            Ok(_) => println!("cargo:warning=✓ {}", filename),
            Err(e) => println!("cargo:warning=✗ Error descargando {}: {}", filename, e),
        }
    }
}

fn download_ocr_models(dir: &Path) {
    println!("cargo:warning=Descargando modelos OCR sherpa-onnx PP-OCRv4...");

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .expect("Failed to create HTTP client");

    for (filename, url) in OCR_MODELS {
        let dest = dir.join(filename);
        if dest.exists() {
            println!("cargo:warning=Modelo OCR {} ya existe, saltando", filename);
            continue;
        }

        println!("cargo:warning=Descargando {} desde {}", filename, url);

        match download_file(&client, url, &dest) {
            Ok(_) => println!("cargo:warning=✓ {}", filename),
            Err(e) => println!("cargo:warning=✗ Error descargando {}: {}", filename, e),
        }
    }
}

fn download_file(client: &reqwest::blocking::Client, url: &str, dest: &Path) -> anyhow::Result<()> {
    const MAX_RETRIES: u32 = 3;

    for attempt in 1..=MAX_RETRIES {
        match client.get(url).send() {
            Ok(mut resp) => {
                if resp.status().is_success() {
                    let mut file = fs::File::create(dest)?;
                    resp.copy_to(&mut file)?;
                    return Ok(());
                } else {
                    eprintln!("HTTP {}: {}", resp.status(), url);
                }
            }
            Err(e) => {
                eprintln!("Intento {}/{} fallido: {}", attempt, MAX_RETRIES, e);
            }
        }

        if attempt < MAX_RETRIES {
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
    }

    anyhow::bail!("Falló descarga después de {} intentos", MAX_RETRIES)
}

fn copy_models_to_out_dir(translation_dir: &Path, ocr_dir: &Path, out_dir: &Path) {
    let out_models = out_dir.join("models");
    let out_translation = out_models.join("translation");
    let out_ocr = out_models.join("ocr");

    fs::create_dir_all(&out_translation).ok();
    fs::create_dir_all(&out_ocr).ok();

    if let Ok(entries) = fs::read_dir(translation_dir) {
        for entry in entries.flatten() {
            let dest = out_translation.join(entry.file_name());
            fs::copy(entry.path(), &dest).ok();
        }
    }

    if let Ok(entries) = fs::read_dir(ocr_dir) {
        for entry in entries.flatten() {
            let dest = out_ocr.join(entry.file_name());
            fs::copy(entry.path(), &dest).ok();
        }
    }

    println!("cargo:rustc-env=TRANSLATION_MODELS_DIR={}", out_translation.display());
    println!("cargo:rustc-env=OCR_MODELS_DIR={}", out_ocr.display());
}

fn generate_model_paths(translation_dir: &Path, ocr_dir: &Path) {
    // Escribir en OUT_DIR: nunca en src/ (evita rutas absolutas commiteadas)
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    fs::create_dir_all(&out_dir).ok();

    let mut content = String::from("// Rutas de modelos generadas automáticamente por build.rs\n// NO EDITAR MANUALMENTE\n\n");

    content.push_str(&format!(
        "pub const TRANSLATION_MODELS_DIR: &str = \"{}\";\n",
        translation_dir.display().to_string().replace('\\', "\\\\")
    ));

    content.push_str(&format!(
        "pub const OCR_MODELS_DIR: &str = \"{}\";\n",
        ocr_dir.display().to_string().replace('\\', "\\\\")
    ));

    content.push_str("\n/// Modelos de traducción disponibles\n");
    content.push_str("pub const AVAILABLE_TRANSLATION_MODELS: &[(&str, &str, &str)] = &[\n");
    for (from, to, filename) in ARGOS_MODELS {
        content.push_str(&format!("    (\"{}\", \"{}\", \"{}\"),\n", from, to, filename));
    }
    content.push_str("];\n");

    content.push_str("\n/// Modelos OCR disponibles\n");
    content.push_str("pub const AVAILABLE_OCR_MODELS: &[(&str, &str)] = &[\n");
    for (filename, _) in OCR_MODELS {
        content.push_str(&format!("    (\"{}\", \"\"),\n", filename));
    }
    content.push_str("];\n");

    let generated_path = out_dir.join("model_paths.rs");
    fs::write(&generated_path, content).expect("Failed to write generated model paths");
    println!("cargo:warning=Generado {}", generated_path.display());
}