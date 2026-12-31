# RustyTranslate para Android

El APK ARM64 utiliza GameActivity y los mismos modelos locales que escritorio. Se accede a imágenes mediante el selector de documentos y texto mediante el portapapeles nativo, siempre por una acción del usuario. La aplicación conserva los ajustes y modelos en su almacenamiento privado; el APK no tiene acceso general a todos los archivos del teléfono.

Para compilación reproducible, consulta .github/workflows/validate-build.yml, que prepara NDK 26.3.11579264, cargo-ndk 4.1.2, Java 17 y Gradle 8.11.1, verifica el runtime ONNX Runtime ARM64 y el modelo latino mediante SHA-256, compila la biblioteca Rust y crea el APK de validación.

La aplicación solo requiere acceso de red para la descarga manual de modelos de idioma. OCR y traducciones con modelos instalados se ejecutan sin red. Los APK candidatos son de perfil release no depurable, firmados temporalmente con un certificado de desarrollo. El flujo manual de publicación vuelve a firmar el mismo contenido con el certificado permanente sin recompilar. No son firmas de distribución hasta ese paso. Debe realizarse la prueba real en un dispositivo ARM64 antes de declarar compatibilidad.

## APK de prueba sin borrar datos antiguos

El artefacto adicional Android ARM64 Pruebas usa el identificador de aplicación
com.rustytranslate.app.validation.final y se instala al lado de RustyTranslate. Tiene
el mismo binario nativo ARM64 y ONNX Runtime byte a byte que el APK candidato
normal, pero su nombre visible es RustyTranslate Pruebas final. Así no se modifica
ni desinstala la aplicación anterior. Este APK es exclusivamente para validar
la interfaz y las funciones en un teléfono. No es el instalador oficial.

En móvil, pulsa Escribir o el cuadro Original. Se abre un editor Android nativo
que admite autocompletado, acentos y varias líneas; pulsa Traducir para enviar el
texto a la interfaz y realizar la traducción local. El teclado anterior no
entregaba eventos de texto fiables a winit GameActivity; el nuevo editor no
depende de esos eventos. No descarga modelos automáticamente: el botón Modelos
muestra el par necesario cuando falta la descarga inicial.

El OCR admite PNG, JPEG, BMP, TIFF, WebP y GIF (primer fotograma), y respeta
la orientación EXIF de las fotografías. HEIC/HEIF y AVIF no se decodifican en
esta versión: exporta esas imágenes como JPEG o PNG antes de elegirlas. Los
errores se mantienen visibles en la pestaña OCR. El selector limita archivos a
32 MB; el decodificador limita las dimensiones a 8192 píxeles por lado y aplica
un presupuesto de 128 MiB para la salida de imagen.
