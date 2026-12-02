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
| [image](https://github.com/image-rs/image) | Leer y guardar fotos | MIT / Apache 2.0 |
| [Tauri](https://tauri.app) | Ventana de la aplicación | MIT / Apache 2.0 |
| [FFmpeg](https://ffmpeg.org/) (compilación de [BtbN](https://github.com/BtbN/FFmpeg-Builds)) | Leer y guardar vídeo y audio | GPL v3 |

FFmpeg se incluye como programa independiente (`ombra-ffmpeg`), no se enlaza con el código
de Ombra. Su código fuente está disponible en https://ffmpeg.org/download.html y en
https://github.com/BtbN/FFmpeg-Builds.
