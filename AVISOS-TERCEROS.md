# Componentes de terceros

[English](THIRD-PARTY-NOTICES.md) · **Castellano** · [Català](AVISOS-TERCERS.md)

Ombra (licencia MIT) usa o se distribuye junto con estos componentes:

| Componente | Para qué | Licencia |
|---|---|---|
| [YuNet](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet) (OpenCV Zoo) | Modelo que detecta las caras (va incrustado) | MIT |
| [tract](https://github.com/sonos/tract) | Ejecuta el modelo de caras | MIT / Apache 2.0 |
| [image](https://github.com/image-rs/image) | Leer y guardar fotos | MIT / Apache 2.0 |
| [Tauri](https://tauri.app) | Ventana de la aplicación | MIT / Apache 2.0 |
| [FFmpeg](https://ffmpeg.org/) (compilación de [BtbN](https://github.com/BtbN/FFmpeg-Builds)) | Leer y guardar vídeo y audio | GPL v3 |

FFmpeg se incluye como programa independiente (`ombra-ffmpeg`), no se enlaza con el código
de Ombra. Su código fuente está disponible en https://ffmpeg.org/download.html y en
https://github.com/BtbN/FFmpeg-Builds.
