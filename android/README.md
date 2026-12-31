# RustyTranslate para Android

El APK ARM64 utiliza GameActivity y los mismos modelos locales que escritorio. Se accede a imágenes mediante el selector de documentos y texto mediante el portapapeles nativo, siempre por una acción del usuario. La aplicación conserva los ajustes y modelos en su almacenamiento privado; el APK no tiene acceso general a todos los archivos del teléfono.

Para compilación reproducible, consulta .github/workflows/validate-build.yml, que prepara NDK 26.3.11579264, cargo-ndk 4.1.2, Java 17 y Gradle 8.11.1, verifica el runtime ONNX Runtime ARM64 y el modelo latino mediante SHA-256, compila la biblioteca Rust y crea el APK de validación.

La aplicación solo requiere acceso de red para la descarga manual de modelos de idioma. OCR y traducciones con modelos instalados se ejecutan sin red. Los APK de validación son debug-signed; no son firmas de distribución. Debe realizarse la prueba real en un dispositivo ARM64 antes de declarar compatibilidad.
