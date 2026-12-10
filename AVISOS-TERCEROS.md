# Componentes de terceros

[English](THIRD-PARTY-NOTICES.md) · **Castellano** · [Català](AVISOS-TERCERS.md)

Ombra (licencia MIT) usa o se distribuye junto con estos componentes:

| Componente | Para qué | Licencia |
|---|---|---|
| [YuNet](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet) (OpenCV Zoo) | Modelo que detecta las caras (va incrustado) | MIT |
| [PP-OCRv3](https://github.com/opencv/opencv_zoo/tree/main/models/text_detection_ppocr) ([PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR), vía OpenCV Zoo) | Modelo que detecta el texto: matrículas, carteles... (va incrustado) | Apache 2.0 |
| [tract](https://github.com/sonos/tract) | Ejecuta los modelos de caras y de texto | MIT / Apache 2.0 |
| [Whisper](https://github.com/openai/whisper) (modelo «base», en el formato de [whisper.cpp](https://github.com/ggml-org/whisper.cpp)) | Modelo que transcribe la voz para encontrar datos personales (`ombra-whisper.bin`) | MIT |
| [whisper.cpp](https://github.com/ggml-org/whisper.cpp) y [whisper-rs](https://codeberg.org/tazz4843/whisper-rs) | Ejecutan el modelo de voz | MIT / Unlicense |
| [Vulkan Loader](https://github.com/KhronosGroup/Vulkan-Loader) (Khronos) | `vulkan-1.dll` en Windows: transcribir con la tarjeta gráfica | Apache 2.0 |
| [ureq](https://github.com/algesten/ureq) y [sha2](https://github.com/RustCrypto/hashes) | Descargar y comprobar el modelo de voz preciso (opcional: Whisper «small», MIT) | MIT / Apache 2.0 |
| [image](https://github.com/image-rs/image) | Leer y guardar fotos | MIT / Apache 2.0 |
| [kamadak-exif](https://github.com/kamadak/exif-rs) | Informe: qué datos ocultos (EXIF) tenía una foto, sin guardarlos | BSD-2-Clause |
| [Tauri](https://tauri.app) | Ventana de la aplicación | MIT / Apache 2.0 |
| [FFmpeg](https://ffmpeg.org/) (compilación propia y recortada: `scripts/ffmpeg-minimo.sh`) | Leer y guardar vídeo y audio (`ombra-ffmpeg`, `ombra-ffprobe`) | GPL v3 |
| [x264](https://www.videolan.org/developers/x264.html), [LAME](https://lame.sourceforge.io/), [Opus](https://opus-codec.org/), [dav1d](https://code.videolan.org/videolan/dav1d) | Compilados dentro de FFmpeg: H.264, MP3, Opus y AV1/AVIF | GPL v2 / LGPL / BSD / BSD |

FFmpeg se incluye como programa independiente (`ombra-ffmpeg`), no se enlaza con el código
de Ombra. Su código fuente está disponible en https://ffmpeg.org/download.html y en
https://ffmpeg.org/releases/.
