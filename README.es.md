<p align="center">
  <img src="build/icon.png" width="112" alt="Icono de Ombra">
</p>

<h1 align="center">Ombra</h1>

<div align="center">

[English](README.md) · **Castellano** · [Català](README.ca.md)

</div>

<p align="center">
  <b>Ombra</b> anonimiza fotos, vídeos y audios: encuentra y tapa las caras y el texto (matrículas,
  carteles, documentos), cambia la voz, pita los nombres y teléfonos dichos en voz alta y borra los
  datos ocultos. Antes de guardar, ves exactamente qué se va a tapar y decides tú.<br>
  <b>Todo se procesa en tu ordenador</b>: nada se sube a internet.
</p>

<p align="center">
  Hecho en <b>Rust</b> + <a href="https://tauri.app">Tauri 2</a> · Windows, Mac y Linux · portable e instalable ·
  en 7 idiomas
</p>

---

## Qué hace

- **Fotos** → encuentra todas las caras (también pequeñas o lejanas) y todo el texto escrito, y
  los tapa.
- **Vídeos** → busca caras y texto en cada fotograma **usando todos los núcleos de la CPU**, los
  **sigue** aunque se muevan y rellena los momentos en los que el detector los pierde (de perfil,
  tapados un instante, movidos). Además **cambia la voz** y **pita** los nombres, teléfonos y
  direcciones dichos en voz alta.
- **Audios** (notas de voz, entrevistas…) → cambia la voz y pita los datos personales que se dicen.
- **Borra los datos ocultos**: ubicación GPS, modelo del móvil, fecha, autor…
- Arrastras archivos o carpetas enteras y se analizan uno tras otro, en cola. El original no se
  toca: el resultado se guarda como `nombre_anonimo.ext`.

| Ajuste | Opciones |
|---|---|
| Caras | Pixelar · Desenfocar · Tapar (óvalo negro) |
| Voz | Otra persona · Grave · Aguda · Robot · Sin cambiar |
| Búsqueda de caras | Rápida · A fondo (caras pequeñas en vídeos grandes, más lenta) |
| Texto | Tapar (matrículas, carteles, documentos, pantallas…) · No tapar |
| Datos dichos en voz alta | Pitido · Silencio · No tocar |
| Antes de guardar | Revisar · Guardar directamente |
| Guardar en | Junto al original · otra carpeta |
| Calidad *(más opciones)* | Normal · Alta · Archivo pequeño (para enviar por mensaje o correo) |
| Tarjeta gráfica *(más opciones)* | Usarla (la voz se transcribe y los vídeos se guardan más rápido) · No |
| Sensibilidad *(más opciones)* | Baja (menos recuadros equivocados) · Normal · Alta (encuentra más caras) |
| Transcripción *(más opciones)* | Básica (incluida) · Precisa (se descarga una vez, 190 MB; entiende mejor nombres y catalán) |
| Idioma de lo que se dice *(más opciones)* | Detectar · Català · Castellano · English · Euskara · Français · Galego · Português |
| Buscar actualizaciones *(más opciones)* | Sí · No |

## Formatos

| | Abre | Guarda como |
|---|---|---|
| Fotos | JPG, PNG, WebP, TIFF, BMP, **HEIC/HEIF** (iPhone), AVIF | el mismo formato; HEIC y AVIF como JPG |
| Vídeos | MP4, MOV, MKV, AVI, WebM, WMV, 3GP, MTS, MPG, **GIF animados** | MP4 (H.264 + AAC); los GIF como GIF |
| Audios | MP3, WAV, M4A, AAC, OGG, Opus, FLAC, WMA, AMR | el mismo formato (o M4A) |

De un vídeo se conserva solo la primera pista de audio, y las pistas de subtítulos se quitan
(pueden contener nombres). Cuando pasa, Ombra lo dice en la revisión y al terminar.

Los vídeos HDR (los que graban por defecto el iPhone y muchos Android, también en Dolby Vision) se
guardan en color normal (SDR), para que se vean bien en cualquier pantalla y programa, sin quedar
grises y apagados. Las fotos y los vídeos hechos con el móvil en vertical o del revés se guardan
derechos.

## Revisión antes de guardar

Cuando un archivo está analizado, se abre la pantalla de revisión con todo lo que Ombra ha
encontrado:

- **Antes y después a la vez**: arrastra la línea para comparar el original con el resultado, o
  cambia a ver solo el *Original* o solo el *Resultado*.
- **Cada cara y cada texto, con su miniatura.** Elige cuáles se tapan y cuáles quedan a la vista
  (la periodista, el nombre de una tienda que no importa…) con un clic en la lista o en la propia
  imagen.
- **Tapa cualquier otra cosa** arrastrando sobre la imagen: un tatuaje, un uniforme, un objeto…
  Las zonas se pueden mover arrastrándolas, y también con el teclado: *Añadir zona* pone una en el
  centro, las flechas la mueven, <kbd>Alt</kbd> + flechas cambian su tamaño y <kbd>Supr</kbd> la quita.
  En los vídeos, cada zona añadida puede tapar todo el vídeo o solo un tramo (*Empieza aquí* /
  *Termina aquí*), y puede **seguir el movimiento** de lo que hay debajo (una matrícula que pasa,
  alguien que camina).
- **Unir caras**: si la misma persona sale dos veces y aparece como dos caras, se unen y se decide
  una sola vez.
- **Lo que se dice**, palabra a palabra, con las sugeridas ya marcadas. Pulsa una palabra para
  taparla o dejarla. En los vídeos se subraya la palabra que se dice en cada momento.
- **Escucha** antes de guardar: reproduce el sonido *como quedará* (con la voz cambiada y los
  pitidos) o el *original*. Empieza en la última palabra que hayas pulsado, y se resalta la palabra
  que suena.
- **Línea de tiempo** (vídeos): muestra cuándo sale cada cara y cada texto, qué se tapa y cuándo
  hay un pitido. Pulsa una cara para ir a ella; avanza fotograma a fotograma con ← → (Mayús +
  flecha = un segundo).
- **Cómo se tapa** se puede cambiar en cada archivo sin tocar los ajustes generales.

Lo que decides se va guardando: si cierras Ombra con archivos a medias o pendientes de revisar, al
volver a abrirlo siguen ahí. Los audios se abren directamente en lo que se dice. *Guardar* aplica lo que has decidido; si hay
más archivos esperando, se abre el siguiente. Si en los ajustes eliges **Guardar directamente**,
se tapa todo lo encontrado y todas las palabras sugeridas sin preguntar: útil para lotes grandes.
Con varios archivos esperando, *Guardar todos* en la lista los guarda de una vez.

## Informe

Cuando un archivo está terminado, **Informe** muestra qué se le ha hecho:

- **Datos ocultos que tenía el original**: ubicación (GPS), modelo del móvil o la cámara, fecha,
  autor, números de serie, una copia pequeña de la foto sin tapar dentro del archivo…
- **Comprobación**: Ombra vuelve a leer el archivo guardado y confirma que ya no queda ninguno.
- **Qué se ha tapado**: caras, textos, zonas, palabras con pitido, voz cambiada y pistas quitadas.

El informe solo dice qué tipo de datos había, nunca su contenido. Se puede copiar o guardar como
archivo de texto, por ejemplo para dejar constancia del trabajo.

## Accesibilidad

El botón de accesibilidad de arriba a la derecha (o <kbd>F1</kbd>) abre:

- **Tema**: el del sistema, claro u oscuro.
- **Tamaño del texto**: normal, grande o muy grande (se amplía toda la ventana).
- **Contraste alto**: blanco y negro, con bordes y marcas de foco más gruesos.
- **Animaciones**: las del sistema, o reducidas (ninguna).
- **Aviso al terminar**: una notificación del sistema cuando acaba la cola, si Ombra no está delante.

Todo se puede usar con el teclado (<kbd>Ctrl</kbd>+<kbd>O</kbd> elegir archivos,
<kbd>Ctrl</kbd>+<kbd>⇧</kbd>+<kbd>O</kbd> elegir carpeta, <kbd>Ctrl</kbd>+<kbd>↵</kbd> guardar en la
revisión, <kbd>Esc</kbd> cerrar; en la revisión también se añaden, mueven y quitan zonas) y con lectores de pantalla: cada control tiene nombre, las barras de
progreso dicen cuánto lleva cada archivo y Ombra avisa cuando uno termina, da error o está listo
para revisar.

## Idiomas

Ombra está en **català**, **castellano**, **inglés**, **euskera**, **francés**, **gallego** y **portugués**:

- **Instalador de Windows**: lo primero que pregunta es el idioma, y la aplicación se abre ya en ese idioma.
- **Versiones portables y .deb**: la primera vez que se abre aparece una pantalla para elegir el
  idioma (sugiere el del sistema).
- Se puede cambiar en cualquier momento con el selector de arriba a la derecha.

## Descargas

En **[Releases](../../releases)**:

| Sistema | Instalable | Portable (no instala nada) |
|---|---|---|
| **Windows 10/11** | `Ombra-x.y.z-Windows-Instalador.exe` | `Ombra-x.y.z-Windows-Portable.zip` |
| **Linux** (x64) | `Ombra-x.y.z-Linux-Instalador.deb` | `Ombra-x.y.z-Linux-Portable.AppImage` |
| **Mac** (Apple Silicon: M1 y posteriores) | `Ombra-x.y.z-Mac-AppleSilicon.dmg` | — |
| **Mac** (Intel) | `Ombra-x.y.z-Mac-Intel.dmg` | — |

- **Windows portable**: descomprime el `.zip` donde quieras (también en un USB) y abre
  `Ombra.exe`. Los ajustes se guardan en `Ombra-datos`, al lado: no deja rastro en el PC. Deja
  `ombra-whisper.bin` (el modelo de voz) en la misma carpeta.
  Usa WebView2, que ya viene con Windows 10 y 11.
- **Linux AppImage**: `chmod +x Ombra-*.AppImage` y doble clic.
- **Linux .deb**: `sudo apt install ./Ombra-*-Linux-Instalador.deb`
- **Mac**: abre el `.dmg` y arrastra Ombra a Aplicaciones. Como no está firmado por Apple, la
  primera vez macOS no deja abrirlo: ve a *Ajustes del Sistema → Privacidad y seguridad* y pulsa
  *Abrir igualmente*.

**Desde el explorador de archivos:** en Windows, el botón derecho sobre una foto, un vídeo, un audio
o una carpeta tiene *Anonimizar con Ombra* (en Windows 11, dentro de *Mostrar más opciones*). En Mac
y Linux, Ombra aparece en *Abrir con*.

**Actualizaciones:** al abrir, Ombra mira en GitHub si hay una versión nueva y lo avisa. El
instalador de Windows, el Mac y el AppImage se actualizan solos con un clic; las versiones portables
y el `.deb` llevan a la página de descargas. Se puede desactivar en *Más opciones*.

## Por qué Rust y Tauri

| | Ombra (Rust + Tauri) | Una app típica con Electron |
|---|---|---|
| Programa | ~15 MB | ~150 MB (incluye un Chromium entero) |
| Memoria en reposo | ~40–80 MB | ~200–300 MB |
| Procesado | código nativo, todos los núcleos | JavaScript, un núcleo |

La interfaz usa el motor web que ya trae el sistema (WebView2 en Windows, WebKit en Mac, WebKitGTK en Linux).
Los detectores de caras y de texto se ejecutan con [tract](https://github.com/sonos/tract), ONNX
en Rust puro: no hace falta ninguna DLL y los modelos van incrustados en el ejecutable. La voz se
transcribe con [whisper.cpp](https://github.com/ggml-org/whisper.cpp), compilado dentro del
programa. Al lado van dos piezas: el **modelo de voz de Whisper** (~80 MB) y **ffmpeg**, para leer y
guardar vídeo y audio. El ffmpeg de Ombra se compila con solo lo que usa (los formatos que abre y
guarda, H.264, MP3, Opus, AV1 y la compresión con tarjeta gráfica): ~18 MB en lugar de los ~180 MB
habituales.

## Cómo funciona

**Caras.** [YuNet](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet)
(OpenCV Zoo), un detector de caras pequeño y preciso. En los vídeos se hace en dos pasadas:

1. Se analiza el vídeo (a 1280 px como máximo, varios fotogramas a la vez en paralelo) y se sigue
   cada cara de un fotograma a otro. Los huecos de hasta ~1,5 s en los que no se detecta se
   rellenan interpolando, y se tapa unos fotogramas de más al principio y al final. *Mejor tapar
   de más que de menos.*
2. Se vuelve a leer el vídeo a resolución completa, se tapa lo decidido en la revisión y se guarda
   en MP4 (H.264 + AAC). Si hay una tarjeta gráfica que sepa comprimir vídeo (NVIDIA NVENC, o AMD
   AMF en Windows), se usa; si falla, sigue el procesador sin perder nada.

El pixelado usa pocos cuadrados por cara, así que no se puede reconstruir; el desenfoque parte
también de un pixelado por el mismo motivo.

**Voz.** Una voz se reconoce por su **tono** (lo grave o agudo) y su **timbre** (los formantes,
que dependen de la forma de la garganta y la boca). Ombra cambia los dos **por separado**:
el tono, estirando el audio con WSOLA y remuestreándolo; el timbre, deformando la envolvente del
espectro (cepstro) con un factor que además varía lentamente en el tiempo. Así no basta con
"deshacer" un cambio de tono para recuperar la voz. La duración no cambia: el audio sigue
sincronizado con el vídeo.

**Texto.** [PP-OCRv3](https://github.com/opencv/opencv_zoo/tree/main/models/text_detection_ppocr)
(PaddleOCR, vía OpenCV Zoo) encuentra dónde hay texto escrito; no lo lee, solo lo marca para
taparlo. En los vídeos lo busca dos veces por segundo y lo sigue como a las caras. El texto se tapa
con un rectángulo entero, en cuadros de media letra de alto, para que no se pueda leer.

**Datos personales dichos en voz alta.** El audio se transcribe en tu ordenador con
[Whisper](https://github.com/openai/whisper) (el modelo «base», que entiende català, castellano,
inglés y muchos idiomas más), palabra a palabra y con el momento en que se dice cada una. Se
marcan las que parecen datos personales: nombres, números (teléfonos, DNI, portales), correos y lo
que viene después de «me llamo» o «calle». Al guardar, esos momentos se tapan con un pitido o con
silencio, después de cambiar la voz.

Si hay tarjeta gráfica, la transcripción la usa: Vulkan en Windows y Linux (NVIDIA, AMD o Intel,
también las integradas) y Metal en Mac. Va varias veces más rápido, sobre todo con el modelo
preciso. Si no hay ninguna que sirva, o se ha desactivado en «Más opciones», se hace con el
procesador y el resultado es el mismo. En «Más opciones», debajo de «Tarjeta gráfica», se ve con
cuál se transcribe.

## Licencia

[MIT](LICENSE). Los componentes de terceros tienen sus propias licencias: ver
[AVISOS-TERCEROS.md](AVISOS-TERCEROS.md).
