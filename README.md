<p align="center">
  <img src="assets/banner.png" alt="RustyTranslate" width="100%">
</p>

<!-- Social preview de GitHub: subir assets/github-social.png en Settings -> Social preview (GitHub no lo lee del repo) -->

# RustyTranslate 🌐

Traductor nativo offline con OCR integrado, construido en Rust con egui, sherpa-onnx y argos-translate. Para Windows, macOS, Linux y Android.

![Rust](https://img.shields.io/badge/rust-1.75+-orange.svg)
![License](https://img.shields.io/badge/license-MIT%2FApache--2.0-blue.svg)
![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Android-lightgrey.svg)

## Características

- 🌐 **Traducción 100% offline** - Sin conexión a internet requerida
- 📷 **OCR integrado** - Extraer texto de imágenes (PP-OCRv4 via sherpa-onnx)
- 🔒 **Privacidad total** - Tus datos nunca salen de tu dispositivo
- ⚡ **Rápido y nativo** - Interfaz nativa con egui, single binary
- 🌍 **50+ idiomas** - Soporte para pares de idiomas principales
- 📋 **Portapapeles** - Traducir/OCR directo desde portapapeles
- ⌨️ **Atajos globales** - Ctrl+Shift+T para traducir portapapeles
- 📜 **Historial** - Historial persistente con exportación JSON/CSV
- 🎨 **Temas** - Claro, oscuro y automático

## Capturas de pantalla

*Próximamente...*

## Instalación

### Descargar binarios
Ve a [Releases](https://github.com/Rocan2007yt/RustyTranslate/releases) para descargar el instalador para tu plataforma:
- Windows: `.exe` (portable, sin instalar)
- macOS: `.dmg`
- Linux: `.deb` / `.AppImage`
- Android: `.apk` (arm64, instalable por sideload)

### Compilar desde fuente

```bash
# Requisitos: Rust 1.75+, Python 3.8+ (para argos-translate)
git clone https://github.com/Rocan2007yt/RustyTranslate
cd traductor-rust
cargo build --release
```

El binario estará en `target/release/rustytranslate` (o `rustytranslate.exe` en Windows). La app se muestra como **RustyTranslate** en todas las plataformas.

Para el instalador/bundle de tu plataforma (requiere `cargo-bundle`):

```bash
# Pin 0.7.0: las versiones nuevas rompen el MSI (bug en la tabla Icon)
cargo install cargo-bundle --version 0.7.0
cargo bundle --release
```

Para el APK de Android, ver [`android/README.md`](android/README.md).

## Uso

### Interfaz gráfica
Ejecuta la aplicación y usa la interfaz para:
1. **Traductor**: Escribe o pega texto, selecciona idiomas, traduce
2. **OCR**: Arrastra una imagen, pega desde portapapeles, o selecciona archivo
3. **Historial**: Ver traducciones anteriores, buscar, exportar

### Atajos globales (por defecto)
| Atajo | Acción |
|-------|--------|
| `Ctrl+Shift+T` | Traducir portapapeles |
| `Ctrl+Shift+O` | OCR desde portapapeles |
| `Ctrl+Shift+S` | Capturar pantalla |
| `Ctrl+Shift+L` | Intercambiar idiomas |

### Línea de comandos (planeado)
```bash
rustytranslate translate "Hola mundo" --from es --to en
rustytranslate ocr imagen.png --translate --to en
```

## Arquitectura

```
┌─────────────────────────────────────┐
│           egui GUI                  │
├─────────────────────────────────────┤
│  Translator Panel  │  OCR Panel     │
├─────────────────────────────────────┤
│         AppState (Shared)           │
├─────────────┬───────────┬───────────┤
│ Translation │    OCR    │  Language │
│   Engine    │  Engine   │ Detector  │
├─────────────┴───────────┴───────────┤
│      Model Manager + Cache          │
└─────────────────────────────────────┘
```

### Componentes principales

| Componente | Tecnología | Propósito |
|------------|------------|-----------|
| GUI | egui + eframe | Interfaz nativa inmediata |
| Traducción | argos-translate (Python) / OPUS-MT (ONNX) | Traducción offline |
| OCR | sherpa-onnx PP-OCRv4 | Detección + reconocimiento texto |
| Idiomas | lingua-rs | Detección idioma offline |
| Cache | LRU + msgpack | Cache persistente de traducciones |
| Config | serde + dirs | Configuración persistente cross-platform |

## Modelos soportados

### Traducción (argos-translate)
- Español ↔ Inglés, Francés, Alemán, Italiano, Portugués
- Inglés ↔ Francés, Alemán, Chino
- Más pares disponibles para descarga

### OCR (PP-OCRv4)
- Detección: PP-OCRv4_det (2.5 MB)
- Reconocimiento: PP-OCRv4_rec (8 MB)
- Diccionario: 80+ idiomas

## Configuración

La configuración se guarda en los directorios estándar de `RustyTranslate` (vía `ProjectDirs`):

- Windows: `%APPDATA%\com\rustytranslate\RustyTranslate\config\settings.json`
- macOS: `~/Library/Application Support/com.rustytranslate.RustyTranslate/config/settings.json`
- Linux: `~/.config/rustytranslate/RustyTranslate/config/settings.json`

> **Migración:** si vienes de la versión llamada «Traductor Rust», tus ajustes, historial y modelos se migran automáticamente desde `TraductorRust` en el primer arranque.

Los modelos se descargan automáticamente en los directorios de datos de la app.

## Desarrollo

### Estructura del proyecto
```
rustytranslate/
├── src/
│   ├── main.rs              # Entry point
│   ├── app.rs               # App state + eframe loop
│   ├── translation/         # Motores de traducción
│   │   ├── mod.rs           # Translator + cache
│   │   ├── argos.rs         # argos-translate backend
│   │   ├── opus_onnx.rs     # OPUS-MT ONNX backend
│   │   └── cache.rs         # Cache LRU persistente
│   ├── ocr/                 # OCR engines
│   │   ├── mod.rs           # Trait OcrEngine
│   │   ├── sherpa.rs        # sherpa-onnx PP-OCRv4
│   │   └── preprocess.rs    # Preprocesamiento imagen
│   ├── lang/                # Detección idiomas
│   ├── settings/            # Configuración + modelos
│   ├── ui/                  # Paneles UI
│   └── utils/               # Utilidades
├── assets/
│   ├── models/              # Modelos (gitignored)
│   └── icons/
├── build.rs                 # Descarga modelos en build
└── Cargo.toml
```

### Comandos útiles
```bash
# Desarrollo con hot reload
cargo watch -x run

# Tests
cargo test

# Linting
cargo clippy --all-targets --all-features

# Formateo
cargo fmt --all

# Build release optimizado
cargo build --release

# Generar instaladores (requiere cargo-bundle)
cargo bundle --release
```

## Roadmap

- [x] Core: Traducción offline + OCR + GUI
- [x] Cache persistente de traducciones
- [x] Historial con exportación
- [x] Atajos globales
- [x] Marca e icono RustyTranslate en Windows, macOS, Linux y Android (`.exe`/`.dmg`/`.deb`/`.apk`)
- [ ] TTS (Text-to-Speech) integrado
- [ ] Reconocimiento de voz (STT)
- [ ] Plugin para navegadores
- [ ] Sincronización de historial (opcional, encrypted)
- [ ] Más pares de idiomas OPUS-MT
- [ ] Detección de orientación automática en OCR

## Contribuir

1. Fork el repositorio
2. Crea una rama: `git checkout -b feature/nueva-funcionalidad`
3. Commit tus cambios: `git commit -am 'Añadir nueva funcionalidad'`
4. Push: `git push origin feature/nueva-funcionalidad`
5. Abre un Pull Request

## Licencia

Licenciado bajo MIT OR Apache-2.0 a tu elección.

## Agradecimientos

- [egui](https://github.com/emilk/egui) - GUI inmediata en Rust
- [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) - OCR y ASR offline
- [argos-translate](https://github.com/argosopentech/argos-translate) - Traducción offline
- [lingua-rs](https://github.com/pemistahl/lingua-rs) - Detección de idioma
- [ONNX Runtime](https://onnxruntime.ai/) - Inferencia ONNX

---

**¿Te gusta el proyecto?** ⭐ Dale una estrella en GitHub