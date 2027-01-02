<p align="center">
  <img src="assets/banner.png" alt="RustyTranslate" width="100%">
</p>

<!-- Social preview de GitHub: subir assets/github-social.png en Settings -> Social preview (GitHub no lo lee del repo) -->

# RustyTranslate 🌐

Traductor nativo offline con OCR integrado, construido en Rust con egui, Marian OPUS-MT, PaddleOCR y ONNX Runtime. Para Windows, macOS, Linux y Android.

![License](https://img.shields.io/badge/license-MIT%2FApache--2.0-blue.svg)
![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Android-lightgrey.svg)

## Características

- **Traducción local:** instala una vez los modelos de idioma que necesites; después no requiere conexión para traducir.
- **OCR local:** detección PP-OCRv4, reconocimiento latino PP-OCRv5 (incluido el español) o chino PP-OCRv4.
- **Privacidad:** el texto, las imágenes y el historial permanecen en el dispositivo. Solo se conecta a Hugging Face cuando el usuario selecciona la descarga de un modelo público.
- **Modelos verificados:** catálogo con revisiones fijas, tamaño y SHA-256 de cada archivo. No todos los idiomas tienen modelos en ambas direcciones; las traducciones pueden contener errores.
- **Portapapeles y archivos:** escritura/pegado de texto, selección de imágenes; en escritorio también arrastrar/soltar y pegar imágenes.
- **Historial local:** búsqueda, detalle y copia, exportación JSON/CSV en escritorio.
- **Interfaz Liquid Glass:** cinco vistas coordinadas (Traducir, OCR, Historial, Ajustes y Modelos offline), con temas claro, oscuro y automático, icono original, animaciones suaves y diseño adaptado al escritorio y a Android. Consulta [las seis reglas de diseño](docs/desktop-liquid-glass.md).

## Instalación

Ve a [Releases](https://github.com/Rocan2007yt/RustyTranslate/releases) y consulta la versión que se publicó para tu plataforma. La rama de validación **no publica releases automáticamente**.

Formatos objetivo: Windows Setup.exe y ZIP portable; Linux DEB y AppImage x64; macOS DMG Intel y Apple Silicon; Android ARM64 APK. Los artefactos de validación de Actions son temporales y pueden tener firma de desarrollo; no son los releases oficiales.

### Windows: inicio sin terminal

La compilación de lanzamiento de Windows utiliza el subsistema gráfico; al abrir
RustyTranslate se muestra únicamente su interfaz. Los diagnósticos de inicio se
guardan localmente en la carpeta de caché de RustyTranslate, subcarpeta `logs`
(archivos diarios, hasta siete). La compilación de depuración conserva su consola.
Si no se puede escribir el registro, la aplicación puede seguir arrancando.

### Primer arranque

1. OCR puede funcionar sin conexión porque los modelos de reconocimiento se incluyen en el instalador validado.
2. Para traducir, abre **Modelos offline** (en móvil, botón **Modelos**), selecciona el par (p. ej. Español → Inglés), revisa el tamaño y pulsa Descargar. No se descargan modelos automáticamente.
3. Una vez instalado, desconecta Internet: el traductor realiza inferencia local. Para otros pares instala el directo o ambos modelos vía inglés. Si no existen, verás un mensaje de modelo faltante.
4. Selecciona la pestaña OCR para abrir una imagen. En Ajustes puedes elegir reconocimiento latino o chino. El OCR latino no incluye el signo invertido ¡ en su alfabeto; no se garantiza una transcripción exacta de imágenes difíciles.

### Compilar desde fuente (Linux x64)

~~~bash
git clone https://github.com/Rocan2007yt/RustyTranslate
cd RustyTranslate
python3 scripts/fetch_ort_runtime.py linux-x64 ort-runtime
python3 scripts/fetch_latin_ocr.py latin-ocr
export ORT_DYLIB_PATH="$PWD/ort-runtime/libonnxruntime.so"
export RUSTYTRANSLATE_LATIN_MODEL_DIR="$PWD/latin-ocr"
cargo build --locked --release --no-default-features --features ci
cargo run --locked --release --no-default-features --features ci
~~~

Para Windows/macOS usa el script con windows-x64, macos-x64 o macos-arm64 y la biblioteca correspondiente. Los scripts verifican hashes exactos de los modelos y runtime. El compilador no descarga modelos por sí mismo. La ruta RUSTYTRANSLATE_LATIN_MODEL_DIR incorpora las pesas al ejecutable; una compilación de desarrollo sin ellas debe elegir modo chino.

Para Android, ver [android/README.md](android/README.md). Para generar los paquetes nativos reproducibles, consulta el workflow de validación.

### Uso y atajos

Escribe o pega texto. Si el idioma de origen es automático se detecta localmente; en textos muy cortos puede ser necesario seleccionarlo manualmente. El resultado actual aparece después de una breve espera; una respuesta vieja no sustituye una edición nueva.

| Atajo de escritorio (si el sistema permite registrarlo) | Acción |
|---|---|
| Ctrl+Shift+T | Traducir texto del portapapeles |
| Ctrl+Shift+O | Abrir imagen del portapapeles para OCR |
| Ctrl+Shift+S | Ayuda para capturar pantalla con las herramientas del sistema |
| Ctrl+Shift+W | Mostrar ventana |
| Ctrl+Shift+L | Intercambiar idiomas |

Los atajos globales pueden no estar disponibles en Wayland o si otra aplicación los ha reservado. En Android se usa el selector de documentos y el portapapeles nativo.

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
| GUI | egui + eframe | Interfaz nativa |
| Traducción | OPUS-MT Marian + ONNX Runtime | Inferencia encoder y decoder local |
| OCR | PaddleOCR + ONNX Runtime | Detección y reconocimiento de texto |
| OCR alternativo | Tesseract local (instalación externa; escritorio) | OCR opcional |
| Idiomas | lingua-rs | Detección del origen offline |
| Historial | MessagePack | Historial persistente local |

El código conserva Argos como opción de compilación avanzada en escritorio, no como dependencia de los instaladores nativos de validación.

### Modelos, licencias y configuración

El catálogo exacto de pares se encuentra en [models/opus-catalog.json](models/opus-catalog.json). El backend puede usar inglés como idioma intermedio si ambas direcciones están instaladas. La longitud máxima por consulta depende del modelo; si se supera, divide el texto. El decoder utiliza generación greedy acotada.

La configuración y los modelos se guardan en la carpeta de datos de cada sistema; la ventana Modelos offline muestra la ruta real. Android usa almacenamiento privado de la aplicación. La variable RUSTYTRANSLATE_MODELS_DIR permite especificar un directorio de modelos local para pruebas o desarrollo.

Los modelos y runtime mantienen las licencias y la atribución de sus autores: [procedencia y licencias](assets/licenses/MODELS.md).

### Pruebas

~~~bash
python3 scripts/fetch_test_model.py test-models --pair es-en
python3 scripts/fetch_test_model.py test-models --pair en-es
export RUSTYTRANSLATE_TEST_TRANSLATION_MODELS="$PWD/test-models"
cargo test --locked --release --no-default-features --features ci
cargo fmt --all -- --check
~~~

La validación incluye detección de bloqueos en el primer frame, OCR de imágenes distintas y texto español con diacríticos, traducción real de dos entradas diferentes, errores de modelo faltante, Unicode y persistencia. El APK requiere prueba adicional en un equipo Android; un APK compilado y firmado para depuración no prueba su funcionamiento en un teléfono. Tampoco una compilación exitosa por sí sola demuestra instalación y arranque en todos los entornos limpios.

## Roadmap

- Mejorar OCR de orientación y escritura no latina.
- Añadir más modelos verificados en ambas direcciones.
- Traducción por voz y TTS offline.
- Integración de captura directa opcional.
- Pruebas de instalación y ejecución por plataforma.

## Contribuir

1. Fork el repositorio
2. Crea una rama: `git checkout -b feature/nueva-funcionalidad`
3. Commit tus cambios: `git commit -am 'Añadir nueva funcionalidad'`
4. Push: `git push origin feature/nueva-funcionalidad`
5. Abre un Pull Request

## Licencia

El código fuente original de RustyTranslate se ofrece bajo **MIT OR Apache-2.0**, a tu elección:

- [Licencia MIT](LICENSE-MIT)
- [Licencia Apache 2.0](LICENSE-APACHE)

Consulta [LICENSE](LICENSE) para la declaración de licencia dual. Los modelos, runtime y demás componentes de terceros conservan sus licencias y avisos respectivos; consulta [assets/licenses/MODELS.md](assets/licenses/MODELS.md).

## Agradecimientos

- [egui](https://github.com/emilk/egui) - GUI inmediata en Rust
- [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) - Modelos de OCR
- [Helsinki-NLP OPUS-MT](https://huggingface.co/Helsinki-NLP) y [Xenova](https://huggingface.co/Xenova) - Modelos de traducción
- [lingua-rs](https://github.com/pemistahl/lingua-rs) - Detección de idioma
- [ONNX Runtime](https://onnxruntime.ai/) - Inferencia ONNX

---

**¿Te gusta el proyecto?** ⭐ Dale una estrella en GitHub