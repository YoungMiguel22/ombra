<p align="center">
  <img src="build/icon.png" width="112" alt="Icono de Ombra">
</p>

<h1 align="center">Ombra</h1>

<div align="center">

[English](README.md) · **Castellano** · [Català](README.ca.md)

</div>

<p align="center">
  <b>Ombra</b> anonimiza fotos, vídeos y audios: encuentra y tapa las caras (siguiéndolas en los
  vídeos), cambia la voz para que no se reconozca a nadie y borra los datos ocultos. Antes de
  guardar, ves exactamente qué se va a tapar y decides tú.<br>
  <b>Todo se procesa en tu ordenador</b>: nada se sube a internet.
</p>

<p align="center">
  Hecho en <b>Rust</b> + <a href="https://tauri.app">Tauri 2</a> · Windows y Linux · portable e instalable ·
  en català, castellano e inglés
</p>

---

## Qué hace

- **Fotos** → encuentra todas las caras (también pequeñas o lejanas) y las tapa.
- **Vídeos** → busca las caras en cada fotograma **usando todos los núcleos de la CPU**, las
  **sigue** aunque se muevan y rellena los momentos en los que el detector las pierde (de perfil,
  tapadas un instante, movidas). Además **cambia la voz**.
- **Audios** (notas de voz, entrevistas…) → cambia la voz.
- **Borra los datos ocultos**: ubicación GPS, modelo del móvil, fecha, autor…
- Arrastras archivos o carpetas enteras y se analizan uno tras otro, en cola. El original no se
  toca: el resultado se guarda como `nombre_anonimo.ext`.

| Ajuste | Opciones |
|---|---|
| Caras | Pixelar · Desenfocar · Tapar (óvalo negro) |
| Voz | Otra persona · Grave · Aguda · Robot · Sin cambiar |
| Búsqueda de caras | Rápida · A fondo (caras pequeñas en vídeos grandes, más lenta) |
| Antes de guardar | Revisar · Guardar directamente |
| Guardar en | Junto al original · otra carpeta |

## Revisión antes de guardar

Cuando una foto o un vídeo está analizado, se abre la pantalla de revisión con todo lo que Ombra
ha encontrado:

- **Antes y después a la vez**: arrastra la línea para comparar el original con el resultado, o
  cambia a ver solo el *Original* o solo el *Resultado*.
- **Cada cara, con su miniatura.** Elige cuáles se tapan y cuáles quedan a la vista (la
  periodista, la persona que ha aceptado salir…) con un clic en la lista o en la propia imagen.
- **Tapa cualquier otra cosa** arrastrando sobre la imagen: una matrícula, una acreditación, una
  pantalla, el número de un portal… En los vídeos, cada zona añadida puede tapar todo el vídeo o
  solo un tramo (*Empieza aquí* / *Termina aquí*).
- **Línea de tiempo** (vídeos): muestra cuándo sale cada cara y qué se tapa en cada momento.
  Pulsa una cara para ir a ella; avanza fotograma a fotograma con ← → (Mayús + flecha = un
  segundo).
- **Cómo se tapa** se puede cambiar en cada archivo sin tocar los ajustes generales.

*Guardar* aplica lo que has decidido; si hay más archivos esperando, se abre el siguiente. Si en
los ajustes eliges **Guardar directamente**, se tapa todo lo encontrado sin preguntar: útil para
lotes grandes. Con varios archivos esperando, *Guardar todos* en la lista los guarda de una vez.

## Idiomas

Ombra está en **català**, **castellano** e **inglés**:

- **Instalador de Windows**: lo primero que pregunta es el idioma, y la aplicación se abre ya en ese idioma.
- **Versiones portables y .deb**: la primera vez que se abre aparece una pantalla para elegir el
  idioma (sugiere el del sistema).
- Se puede cambiar en cualquier momento con el selector de arriba a la derecha.
- La herramienta de consola usa `--idioma ca|es|en` (o el idioma del sistema).

## Descargas

En **[Releases](../../releases)**:

| Sistema | Instalable | Portable (no instala nada) |
|---|---|---|
| **Windows 10/11** | `Ombra-x.y.z-Windows-Instalador.exe` | `Ombra-x.y.z-Windows-Portable.zip` |
| **Linux** (x64) | `Ombra-x.y.z-Linux-Instalador.deb` | `Ombra-x.y.z-Linux-Portable.AppImage` |

- **Windows portable**: descomprime el `.zip` donde quieras (también en un USB) y abre
  `Ombra.exe`. Los ajustes se guardan en `Ombra-datos`, al lado: no deja rastro en el PC.
  Usa WebView2, que ya viene con Windows 10 y 11.
- **Linux AppImage**: `chmod +x Ombra-*.AppImage` y doble clic.
- **Linux .deb**: `sudo apt install ./Ombra-*-Linux-Instalador.deb`

## Por qué Rust y Tauri

| | Ombra (Rust + Tauri) | Una app típica con Electron |
|---|---|---|
| Programa | ~10 MB | ~150 MB (incluye un Chromium entero) |
| Memoria en reposo | ~40–80 MB | ~200–300 MB |
| Procesado | código nativo, todos los núcleos | JavaScript, un núcleo |

La interfaz usa el motor web que ya trae el sistema (WebView2 en Windows, WebKitGTK en Linux).
El detector de caras se ejecuta con [tract](https://github.com/sonos/tract), ONNX en Rust puro:
no hace falta ninguna DLL y el modelo va incrustado en el ejecutable. Lo único externo es
**ffmpeg**, que se incluye al lado del programa para leer y guardar vídeo y audio (es la parte
que más ocupa de la descarga).

## Cómo funciona

**Caras.** [YuNet](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet)
(OpenCV Zoo), un detector de caras pequeño y preciso. En los vídeos se hace en dos pasadas:

1. Se analiza el vídeo (a 1280 px como máximo, varios fotogramas a la vez en paralelo) y se sigue
   cada cara de un fotograma a otro. Los huecos de hasta ~1,5 s en los que no se detecta se
   rellenan interpolando, y se tapa unos fotogramas de más al principio y al final. *Mejor tapar
   de más que de menos.*
2. Se vuelve a leer el vídeo a resolución completa, se tapa lo decidido en la revisión y se guarda
   en MP4 (H.264 + AAC).

El pixelado usa pocos cuadrados por cara, así que no se puede reconstruir; el desenfoque parte
también de un pixelado por el mismo motivo.

**Voz.** Una voz se reconoce por su **tono** (lo grave o agudo) y su **timbre** (los formantes,
que dependen de la forma de la garganta y la boca). Ombra cambia los dos **por separado**:
el tono, estirando el audio con WSOLA y remuestreándolo; el timbre, deformando la envolvente del
espectro (cepstro) con un factor que además varía lentamente en el tiempo. Así no basta con
"deshacer" un cambio de tono para recuperar la voz. La duración no cambia: el audio sigue
sincronizado con el vídeo.

## Desarrollo

Necesitas [Rust](https://rustup.rs) y la CLI de Tauri (`cargo install tauri-cli --version "^2"`).
En Linux, además, las [dependencias de Tauri](https://tauri.app/start/prerequisites/)
(`libwebkit2gtk-4.1-dev` y compañía).

```bash
# 1. Descargar el modelo de caras y ffmpeg (no van en el repositorio)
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

### Estructura

```
motor/                   biblioteca en Rust con todo el procesado (sin interfaz)
  src/detector.rs        YuNet: encajado 640x640, mosaicos y decodificación
  src/modelo.rs          carga del modelo con tract (incrustado en el ejecutable)
  src/seguimiento.rs     seguimiento de caras y relleno de huecos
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
scripts/preparar.*       descarga del modelo y de ffmpeg
```

### Añadir o corregir una traducción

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

## Licencia

[MIT](LICENSE). Los componentes de terceros tienen sus propias licencias: ver
[AVISOS-TERCEROS.md](AVISOS-TERCEROS.md).
