# RustyTranslate para Android

APK construido con Gradle + la librería Rust (`librustytranslate.so`,
cdylib con entrypoint `android_main` vía GameActivity/winit).

## Compilar el APK

Requisitos: JDK 17, Android SDK (API 34) + NDK 26, Rust con el target
`aarch64-linux-android` y `cargo-ndk`:

```bash
rustup target add aarch64-linux-android
cargo install cargo-ndk

# 1. Compilar la librería Rust (sin pyo3/hotkeys: backends mock en Android)
cargo ndk -t arm64-v8a build --release --no-default-features --features android --lib

# 2. Copiar la .so a jniLibs
mkdir -p android/app/src/main/jniLibs/arm64-v8a
cp target/aarch64-linux-android/release/librustytranslate.so \
   android/app/src/main/jniLibs/arm64-v8a/

# 3. Empaquetar el APK (firmado con la clave debug: instalable por sideload)
cd android && gradle assembleDebug
# -> app/build/outputs/apk/debug/app-debug.apk
```

En CI (`.github/workflows/build.yml`, job `build-android`) se hace
exactamente esto y el APK se publica en las releases como
`rustytranslate-vX.Y.Z-android-arm64.apk`.

## Notas

- Los iconos de `res/` se regeneran con `python scripts/generate_icons.py`.
- La versión Android usa los backends mock de traducción/OCR (sin conexión):
  argos-translate (Python) y los atajos globales no existen en Android.
