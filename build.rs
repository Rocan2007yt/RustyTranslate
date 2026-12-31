//! Build script: icon and explicitly staged OCR model; never downloads model files.
//!
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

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

    println!("cargo:rustc-check-cfg=cfg(latin_ocr_embedded)");
    println!("cargo:rerun-if-env-changed=RUSTYTRANSLATE_LATIN_MODEL_DIR");
    // Explicit, pre-verified asset installation. No download during build.
    if let Some(dir) = env::var_os("RUSTYTRANSLATE_LATIN_MODEL_DIR") {
        use sha2::{Digest, Sha256};
        let model = PathBuf::from(dir).join("latin_rec.onnx");
        println!("cargo:rerun-if-changed={}", model.display());
        let bytes = fs::read(&model).expect("Latin OCR model missing");
        assert_eq!(bytes.len(), 8042023, "Unexpected Latin OCR model size");
        assert_eq!(
            format!("{:x}", Sha256::digest(&bytes)),
            "7888113072263cb471b93f66dd5e2ad70548dc526fa1ace760d0d973dd121498",
            "Unexpected Latin OCR model hash"
        );
        fs::write(
            PathBuf::from(env::var("OUT_DIR").unwrap()).join("latin_rec.onnx"),
            bytes,
        )
        .expect("Latin model copy");
        println!("cargo:rustc-cfg=latin_ocr_embedded");
    }
    // Inference models are either shipped (OCR) or explicitly downloaded
    // into the user's data directory at runtime (OPUS-MT). Never fetch model
    // files while compiling, nor embed a developer/CI absolute path.
    generate_model_paths(
        std::path::Path::new("models/translation"),
        std::path::Path::new("models/ocr"),
    );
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
    content.push_str(
        "    crate::settings::AppSettings::models_dir().join(\"translation\").read_dir()\n",
    );
    content.push_str("        .map(|mut d| d.any(|e| e.is_ok_and(|e| (e.path().is_dir() || e.path().extension().is_some_and(|ext| ext == \"argosmodel\")))))\n");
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
