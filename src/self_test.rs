//! Package smoke test invoked through the real desktop executable.
//! Operates only on synthetic public fixtures and an explicitly supplied test directory.
#[cfg(all(
    feature = "sherpa-ocr",
    feature = "opus-onnx",
    not(target_os = "android")
))]
pub fn run(require_translation: bool) -> anyhow::Result<()> {
    use crate::{
        lang::Language,
        ocr::{sherpa::SherpaOcr, OcrEngine},
        settings::{ModelManager, OcrSettings, TranslationSettings},
        translation::{opus_onnx::OpusOnnxBackend, TranslationBackend},
    };
    use anyhow::ensure;
    use std::{path::PathBuf, sync::Arc};
    let tests = [
        (
            include_bytes!("../tests/fixtures/ocr-rocan.png").as_slice(),
            "ROCAN 4827",
        ),
        (
            include_bytes!("../tests/fixtures/ocr-hola.png").as_slice(),
            "Hola mundo 9135",
        ),
        (
            include_bytes!("../tests/fixtures/ocr-spanish.png").as_slice(),
            "Pingüino, año y canción 4827",
        ),
    ];
    let empty = std::env::temp_dir().join(format!("rustytranslate-smoke-{}", uuid::Uuid::new_v4()));
    // Deliberately do not read user settings, real history, or model cache.
    let ocr = SherpaOcr::new(empty.join("ocr"), OcrSettings::default().into());
    for (bytes, expected) in tests {
        let img = image::load_from_memory(bytes)?.to_rgba8();
        let recognized = ocr.recognize(&img)?;
        ensure!(
            recognized.text == expected,
            "OCR esperado {expected:?}; recibido {:?}",
            recognized.text
        );
        println!("OCR OK: {}", recognized.text);
    }
    let missing = OpusOnnxBackend::new(
        Arc::new(ModelManager::new(
            empty.join("translation"),
            empty.join("ocr"),
        )),
        TranslationSettings::default(),
    );
    ensure!(
        missing
            .translate("Hola mundo", Language::Spanish, Language::English)
            .is_err(),
        "Modelos ausentes deben devolver error"
    );
    println!("Missing local model: explicit error OK");
    if let Some(dir) = std::env::var_os("RUSTYTRANSLATE_TEST_TRANSLATION_MODELS") {
        let manager = Arc::new(ModelManager::new(PathBuf::from(dir), empty.join("ocr")));
        let mut settings = TranslationSettings::default();
        settings.timeout = std::time::Duration::from_secs(90);
        let translator = OpusOnnxBackend::new(manager, settings);
        let hello = translator.translate("Hola mundo.", Language::Spanish, Language::English)?;
        let thanks =
            translator.translate("Muchas gracias.", Language::Spanish, Language::English)?;
        ensure!(
            hello.to_lowercase().contains("hello") && hello.to_lowercase().contains("world"),
            "Traducción inesperada: {hello}"
        );
        ensure!(
            thanks.to_lowercase().contains("thank") && hello != thanks,
            "Traducción inesperada: {thanks}"
        );
        let spanish = translator.translate(
            "The penguin sings a song.",
            Language::English,
            Language::Spanish,
        )?;
        ensure!(
            spanish.to_lowercase().contains("pingüino")
                && spanish.to_lowercase().contains("canción"),
            "Traducción inversa inesperada: {spanish}"
        );
        println!("Translation OK: {hello}; {thanks}; {spanish}");
    } else if require_translation {
        anyhow::bail!("Packaged translation test requires RUSTYTRANSLATE_TEST_TRANSLATION_MODELS");
    } else {
        println!("Translation inference not tested: no explicitly provided test model directory.");
    }
    println!("RustyTranslate package smoke test complete");
    Ok(())
}

#[cfg(not(all(
    feature = "sherpa-ocr",
    feature = "opus-onnx",
    not(target_os = "android")
)))]
pub fn run(_require_translation: bool) -> anyhow::Result<()> {
    anyhow::bail!("Native inference engines are not included in this build")
}
