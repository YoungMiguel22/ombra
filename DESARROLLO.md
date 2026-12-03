# Desarrollo de Ombra

Notas para compilar, probar y publicar Ombra. Para usar la aplicación, ver el [README](README.es.md).

Necesitas [Rust](https://rustup.rs), la CLI de Tauri (`cargo install tauri-cli --version "^2"`) y
[CMake](https://cmake.org), un compilador de C++ y [LLVM/Clang](https://releases.llvm.org) (para
compilar whisper.cpp; en Windows, el compilador de C++ son las Build Tools de Visual Studio que ya
usa Rust).
En Linux, además, las [dependencias de Tauri](https://tauri.app/start/prerequisites/)
(`libwebkit2gtk-4.1-dev` y compañía).

```bash
# 1. Descargar los modelos (caras, texto, voz) y ffmpeg (no van en el repositorio)
bash scripts/preparar.sh                                        # Linux
powershell -ExecutionPolicy Bypass -File scripts\preparar.ps1   # Windows

# 2. Probar y ejecutar
cargo test -p ombra-motor --release   # pruebas del motor
cargo tauri dev                           # abre la aplicación
cargo tauri build                         # crea el instalador del sistema en el que estés
```

Herramienta de consola, útil para carpetas enteras o scripts:

```bash
cargo run --release --bin ombra-cli -- video.mp4 fotos/ --voz grave --efecto desenfocar --salida anonimizados/ --idioma es
```

## Estructura

```
motor/                   biblioteca en Rust con todo el procesado (sin interfaz)
  src/detector.rs        YuNet: encajado 640x640, mosaicos y decodificación
  src/modelo.rs          carga del modelo con tract (incrustado en el ejecutable)
  src/seguimiento.rs     seguimiento de caras y relleno de huecos
  src/texto.rs           detección de texto (PP-OCRv3): del mapa de probabilidad a recuadros
  src/transcripcion.rs   transcripción (Whisper), sugerencia de datos personales y pitidos
  src/revision.rs        revisión: resultado del análisis y plan (qué se tapa y qué no)
  src/imagen.rs          pixelar / desenfocar / tapar
  src/voz.rs             anonimización de voz (WSOLA, remuestreo, formantes, FFT)
  src/ffmpeg.rs          lectura y escritura de vídeo y audio con ffmpeg
  src/foto.rs            fotos (orientación EXIF, guardar sin metadatos)
  src/procesar.rs        fotos, vídeos y audios de principio a fin (análisis en paralelo)
  src/tipos.rs           tipos comunes y mensajes de error en los 3 idiomas
  src/bin/ombra-cli.rs  herramienta de consola
  tests/                 pruebas
src-tauri/               aplicación de escritorio (Tauri 2): ventana, cola, ajustes
  nsis/                  instalador: textos en catalán y guardado del idioma elegido
ui/                      interfaz (HTML, CSS y JavaScript sin dependencias)
  i18n.js                textos de la interfaz en los 3 idiomas
scripts/preparar.*       descarga de los modelos y de ffmpeg (completo, para desarrollar)
scripts/ffmpeg-minimo.sh compila el ffmpeg recortado que usan los instaladores
```

## Añadir o corregir una traducción

- Interfaz: `ui/i18n.js` (un bloque por idioma).
- Mensajes de error y diálogos: llamadas a `tr(idioma, "català", "castellano", "English")` en
  `motor/src/tipos.rs` y `src-tauri/src/main.rs`.
- Instalador de Windows: `src-tauri/nsis/Catalan.nsh` (el castellano y el inglés los trae Tauri).

## Publicar una versión

Las compilaciones las hace GitHub Actions (`.github/workflows/compilar.yml`) en Windows y Linux.

1. Cambia la versión en `Cargo.toml` (`[workspace.package]`) y en `src-tauri/tauri.conf.json`.
2. `git commit -am "Versión 1.1.0"`
3. `git tag v1.1.0 && git push && git push --tags`

En unos minutos aparecen los 4 archivos descargables en **Releases**.
