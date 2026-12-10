# Desarrollo de Ombra

Notas para compilar, probar y publicar Ombra. Para usar la aplicación, ver el [README](README.es.md).

Necesitas [Rust](https://rustup.rs), la CLI de Tauri (`cargo install tauri-cli --version "^2"`) y
[CMake](https://cmake.org), un compilador de C++ y [LLVM/Clang](https://releases.llvm.org) (para
compilar whisper.cpp; en Windows, el compilador de C++ son las Build Tools de Visual Studio que ya
usa Rust).
Para transcribir con la tarjeta gráfica, en Windows hace falta el
[Vulkan SDK](https://vulkan.lunarg.com/sdk/home) (variable `VULKAN_SDK`; `preparar.ps1` copia de ahí
`vulkan-1.dll`, que va junto a `Ombra.exe`) y en Linux `libvulkan-dev` y `glslc` (si tu
distribución no trae `glslc`, también el Vulkan SDK). En Mac se usa
Metal, que ya viene con el sistema.
En Linux, además, las [dependencias de Tauri](https://tauri.app/start/prerequisites/)
(`libwebkit2gtk-4.1-dev` y compañía).

```bash
# 1. Descargar los modelos (caras, texto, voz) y ffmpeg (no van en el repositorio)
bash scripts/preparar.sh                                        # Linux
powershell -ExecutionPolicy Bypass -File scripts\preparar.ps1   # Windows

# 2. Probar y ejecutar
cargo test -p ombra-motor --release   # pruebas del motor
# (con OMBRA_PRUEBA_VOZ=voz.wav también la de Whisper; OMBRA_GPU=1 la hace con la tarjeta)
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
  src/tipos.rs           tipos comunes y elección del idioma de los mensajes (`tr`)
  src/traducciones.rs    mensajes en gallego, euskera, francés y portugués
  src/bin/ombra-cli.rs  herramienta de consola
  tests/                 pruebas
src-tauri/               aplicación de escritorio (Tauri 2): ventana, cola, ajustes
  nsis/                  instalador: textos en catalán, gallego y euskera, y guardado del idioma elegido
ui/                      interfaz (HTML, CSS y JavaScript sin dependencias)
  i18n.js                textos de la interfaz en los 7 idiomas
scripts/preparar.*       descarga de los modelos y de ffmpeg (completo, para desarrollar)
scripts/ffmpeg-minimo.sh compila el ffmpeg recortado que usan los instaladores
```

## Añadir o corregir una traducción

- Interfaz: `ui/i18n.js` (un bloque por idioma).
- Mensajes de error y diálogos: llamadas a `tr(idioma, "català", "castellano", "English")` en
  el motor y en `src-tauri/src/main.rs`. Las versiones en gallego, euskera, francés y portugués
  van en `motor/src/traducciones.rs`, buscadas por el texto en castellano. La prueba
  `motor/tests/traducciones.rs` falla si algún `tr(` nuevo no tiene traducción.
- Instalador de Windows: `src-tauri/nsis/Catalan.nsh`, `Galician.nsh` y `Basque.nsh` (el
  castellano, el inglés, el francés y el portugués los trae Tauri).

## Publicar una versión

Las compilaciones las hace GitHub Actions (`.github/workflows/compilar.yml`) en Windows, Linux y Mac
(Apple Silicon e Intel). ffmpeg se compila recortado con `scripts/ffmpeg-minimo.sh` y queda en caché.

1. Cambia la versión en `Cargo.toml` (`[workspace.package]`) y en `src-tauri/tauri.conf.json`.
2. `git commit -am "Versión X.Y.Z"` y `git push`.
3. `git tag -a vX.Y.Z -m "Ombra X.Y.Z"` y `git push origin vX.Y.Z` (o crear la versión desde la
   web de GitHub con esa etiqueta).

En unos 40 minutos aparecen en **Releases** los archivos descargables: instalador y portable de
Windows, `.deb` y AppImage de Linux, `.dmg` de Mac (Apple Silicon e Intel) y, si las actualizaciones van firmadas,
`latest.json`.

## Actualizaciones automáticas

Ombra consulta `latest.json` en la última versión publicada. Cada actualización va firmada: la clave
pública está en `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`) y la privada tiene que estar
en el secreto del repositorio **`TAURI_SIGNING_PRIVATE_KEY`** (Settings → Secrets and variables →
Actions), sin contraseña. Sin ese secreto todo se compila igual, pero esa versión no llega como
actualización automática.

Guarda la clave privada en un sitio seguro: si se pierde, hay que generar otra pareja
(`cargo tauri signer generate`), cambiar la pública en `tauri.conf.json` y quien tenga una versión
anterior tendrá que instalar la nueva a mano una vez.
