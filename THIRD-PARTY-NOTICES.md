# Third-party components

**English** · [Castellano](AVISOS-TERCEROS.md) · [Català](AVISOS-TERCERS.md)

Ombra (MIT license) uses or is distributed with these components:

| Component | Used for | License |
|---|---|---|
| [YuNet](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet) (OpenCV Zoo) | Face detection model (embedded) | MIT |
| [tract](https://github.com/sonos/tract) | Runs the face model | MIT / Apache 2.0 |
| [image](https://github.com/image-rs/image) | Reading and writing photos | MIT / Apache 2.0 |
| [Tauri](https://tauri.app) | Application window | MIT / Apache 2.0 |
| [FFmpeg](https://ffmpeg.org/) ([BtbN](https://github.com/BtbN/FFmpeg-Builds) build) | Reading and writing video and audio | GPL v3 |

FFmpeg is shipped as a separate program (`ombra-ffmpeg`) and is not linked with Ombra's
code. Its source code is available at https://ffmpeg.org/download.html and
https://github.com/BtbN/FFmpeg-Builds.
